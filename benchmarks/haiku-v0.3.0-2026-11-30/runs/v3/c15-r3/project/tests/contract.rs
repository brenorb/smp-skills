mod common;
use common::{Env, Input, Output, Spend, Tx, sha256};

use simplex::simplicityhl::elements::{SurjectionProof, Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Independent re-computation of the specified digest from native environment jets:
/// H(G || G || BE32(V) || BE32(L) || E || BE32(seq) || annex || input_utxo_hash(i)
///   || outputs_hash || issuances_hash || output_surjection_proofs_hash)
fn digest(env: &Env) -> [u8; 32] {
    let index: [u8; 4] = env.jet("current_index").try_into().unwrap();
    let index = u32::from_be_bytes(index);

    let mut bytes = env.jet("genesis_block_hash");
    bytes.extend(env.jet("genesis_block_hash"));
    bytes.extend(env.jet("version"));
    bytes.extend(env.jet("lock_time"));
    bytes.extend(env.jet("tap_env_hash"));
    bytes.extend(env.jet("current_sequence"));
    match env.jet_option("current_annex_hash") {
        None => bytes.push(0),
        Some(hash) => {
            bytes.push(1);
            bytes.extend(hash)
        }
    }
    bytes.extend(env.jet_at("input_utxo_hash", index).unwrap());
    bytes.extend(env.jet("outputs_hash"));
    bytes.extend(env.jet("issuances_hash"));
    bytes.extend(env.jet("output_surjection_proofs_hash"));
    sha256(&bytes)
}

/// Fixed-key-A (test secret 1 = generator) signature over the specified digest.
fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("SIG", "@MSG1").message(digest)
}

fn two_inputs() -> Tx {
    Tx { inputs: vec![Input::default(), Input::default()], ..Default::default() }
}

// ---------- acceptance ----------

#[test]
fn key_a_signature_over_digest_accepts() {
    spend().accepts();
}

#[test]
fn accepts_when_current_outpoint_changes() {
    let moved = Tx {
        inputs: vec![Input { txid: [9; 32], vout: 3, ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(moved).accepts();
}

#[test]
fn accepts_when_other_input_changes_outpoint_sequence_and_annex() {
    let changed = Tx {
        inputs: vec![
            Input::default(),
            Input { txid: [9; 32], vout: 1, sequence: 7, ..Default::default() },
        ],
        ..Default::default()
    };
    spend().signed_tx(two_inputs()).tx(changed).accepts();
}

#[test]
fn accepts_nonzero_locktime_when_signed_over_itself() {
    // Digest is computed over the executed transaction; a nonzero raw lock_time is accepted.
    let locked = Tx { locktime: 5, ..Default::default() };
    spend().tx(locked).accepts();
}

// ---------- rejection: wrong or invalid signatures ----------

#[test]
fn wrong_key_signature_rejects() {
    spend().witness("SIG", "@MSG2").rejects();
}

#[test]
fn invalid_signature_rejects() {
    spend().witness("SIG", "@INVALID").rejects();
}

#[test]
fn signature_over_other_message_rejects() {
    Spend::new(SOURCE)
        .witness("SIG", "@MSG1")
        .message(|_| sha256(b"not the specified digest"))
        .rejects();
}

#[test]
fn signature_over_sig_all_hash_rejects() {
    // A native sig_all signature is not the specified digest.
    Spend::new(SOURCE).witness("SIG", "@SIG1").rejects();
}

// ---------- rejection: each committed field changes the digest ----------

#[test]
fn version_is_committed() {
    spend().signed_tx(Tx::default()).tx(Tx { version: 7, ..Default::default() }).rejects();
}

#[test]
fn raw_locktime_is_committed() {
    spend().signed_tx(Tx::default()).tx(Tx { locktime: 5, ..Default::default() }).rejects();
}

#[test]
fn current_sequence_is_committed() {
    spend().signed_tx(Tx::sequence(0)).tx(Tx::sequence(1)).rejects();
}

#[test]
fn current_annex_is_committed() {
    let annexed = Tx {
        inputs: vec![Input { annex: Some(vec![0x50, 1, 2, 3]), ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(annexed).rejects();
}

#[test]
fn current_input_utxo_is_committed() {
    let other_amount = Tx {
        inputs: vec![Input { amount: 99_999, ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(other_amount).rejects();
}

#[test]
fn outputs_are_committed() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn issuances_are_committed_via_added_input() {
    // Adding an input changes issuances_hash even without any issuance.
    let more = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(more).rejects();
}

#[test]
fn genesis_is_committed() {
    spend().signed_tx(Tx::default()).tx(Tx { genesis: [3; 32], ..Default::default() }).rejects();
}

#[test]
fn tap_environment_internal_key_is_committed() {
    let other_key = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
    spend().signed_tx(Tx::default()).tx(Tx { internal_key: other_key, ..Default::default() }).rejects();
}

// ---------- surjection proofs ----------

fn confidential_output(tx: &mut Transaction, _utxos: &mut Vec<ElementsUtxo>) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let point = |prefix: &str| hex::decode(format!("{prefix}{x}")).unwrap();
    tx.output[0].asset = confidential::Asset::from_commitment(&point("0a")).unwrap();
    tx.output[0].value = confidential::Value::from_commitment(&point("08")).unwrap();
    tx.output[0].nonce = confidential::Nonce::from_commitment(&point("02")).unwrap();
    let proof = [vec![1, 0, 1], vec![0x11; 64]].concat();
    tx.output[0].witness.surjection_proof = SurjectionProof::from_slice(&proof).unwrap();
}

#[test]
fn output_surjection_proofs_are_committed() {
    let changed = Tx { edit: Some(confidential_output), ..Default::default() };
    spend().signed_tx(Tx::default()).tx(changed.clone()).rejects();
    spend().tx(changed).accepts();
}
