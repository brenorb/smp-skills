mod common;
use common::{Env, Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::elements::{SurjectionProof, Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");
const KEY_B: &str = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

/// Independent reconstruction of the specified digest from native jets:
/// H(G || G || BE32(V) || BE32(L) || E || BE32(seq) || annex_enc || input_utxo_hash(i)
///    || outputs_hash || issuances_hash || output_surjection_proofs_hash)
fn expected_digest(env: &Env) -> [u8; 32] {
    let index = u32::from_be_bytes(env.jet("current_index").try_into().unwrap());
    let mut p = Vec::new();
    p.extend(env.jet("genesis_block_hash"));
    p.extend(env.jet("genesis_block_hash"));
    p.extend(env.jet("version"));
    p.extend(env.jet("lock_time"));
    p.extend(env.jet("tap_env_hash"));
    p.extend(env.jet("current_sequence"));
    match env.jet_option("current_annex_hash") {
        None => p.push(0),
        Some(hash) => {
            p.push(1);
            p.extend(hash);
        }
    }
    p.extend(env.jet_at("input_utxo_hash", index).unwrap());
    p.extend(env.jet("outputs_hash"));
    p.extend(env.jet("issuances_hash"));
    p.extend(env.jet("output_surjection_proofs_hash"));
    sha256(&p)
}

/// Fixed-key-A program, witness SIG signs the custom digest with test secret 1 (= key A).
fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("SIG", "@MSG1").message(expected_digest)
}

fn set_confidential(tx: &mut Transaction, tail: u8) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let point = |prefix: &str| hex::decode(format!("{prefix}{x}")).unwrap();
    tx.output[0].asset = confidential::Asset::from_commitment(&point("0a")).unwrap();
    tx.output[0].value = confidential::Value::from_commitment(&point("08")).unwrap();
    tx.output[0].nonce = confidential::Nonce::from_commitment(&point("02")).unwrap();
    let proof = [vec![1, 0, 1], vec![tail; 64]].concat();
    tx.output[0].witness.surjection_proof = SurjectionProof::from_slice(&proof).unwrap();
}

fn confidential_a(tx: &mut Transaction, _utxos: &mut Vec<ElementsUtxo>) {
    set_confidential(tx, 0x11);
}

fn confidential_b(tx: &mut Transaction, _utxos: &mut Vec<ElementsUtxo>) {
    set_confidential(tx, 0x22);
}

fn two_inputs() -> Tx {
    Tx {
        inputs: vec![Input::default(), Input { txid: [5; 32], amount: 777, ..Default::default() }],
        ..Default::default()
    }
}

// ---------- Acceptance ----------

#[test]
fn accepts_default_transaction_with_key_a_signature() {
    spend().accepts();
}

#[test]
fn accepts_nonzero_genesis_hash_when_signed_with_it() {
    spend().tx(Tx { genesis: [3; 32], ..Default::default() }).accepts();
}

#[test]
fn accepts_present_annex() {
    let tx = Tx {
        inputs: vec![Input { annex: Some(vec![0xaa, 0xbb]), ..Default::default() }],
        ..Default::default()
    };
    spend().tx(tx).accepts();
}

#[test]
fn accepts_confidential_output_when_signed_with_it() {
    let tx = Tx { edit: Some(confidential_a), ..Default::default() };
    spend().tx(tx).accepts();
}

#[test]
fn accepts_changed_outpoint_of_current_input_because_it_is_omitted() {
    let moved = Tx {
        inputs: vec![Input { txid: [9; 32], vout: 3, ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(moved).accepts();
}

#[test]
fn accepts_changed_other_input_outpoint_and_utxo() {
    let base = two_inputs();
    let mut changed = two_inputs();
    changed.inputs[1].txid = [6; 32];
    changed.inputs[1].vout = 9;
    changed.inputs[1].amount = 1;
    spend().signed_tx(base).tx(changed).accepts();
}

// ---------- Rejection: signature material ----------

#[test]
fn rejects_signature_by_another_key() {
    spend().witness("SIG", "@MSG2").rejects();
}

#[test]
fn rejects_invalid_signature() {
    spend().witness("SIG", "@INVALID").rejects();
}

#[test]
fn rejects_standard_sig_all_hash_signature_by_key_a() {
    spend().witness("SIG", "@SIG1").rejects();
}

// ---------- Rejection: committed fields ----------

#[test]
fn rejects_changed_current_sequence() {
    spend().signed_tx(Tx::default()).tx(Tx::sequence(0xffff_fffd)).rejects();
}

#[test]
fn rejects_changed_version() {
    let v3 = Tx { version: 3, ..Default::default() };
    spend().signed_tx(Tx::default()).tx(v3).rejects();
    let v1 = Tx { version: 1, ..Default::default() };
    spend().signed_tx(Tx::default()).tx(v1).rejects();
}

#[test]
fn rejects_changed_lock_time() {
    spend().signed_tx(Tx::default()).tx(Tx::locktime(500)).rejects();
}

#[test]
fn rejects_changed_genesis_hash() {
    let other = Tx { genesis: [7; 32], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(other).rejects();
}

#[test]
fn rejects_changed_internal_key_in_tap_env() {
    let other = Tx { internal_key: KEY_B, ..Default::default() };
    spend().signed_tx(Tx::default()).tx(other).rejects();
}

#[test]
fn rejects_changed_current_asset() {
    let tx = Tx {
        inputs: vec![Input { asset: [2; 32], ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_changed_current_amount() {
    let tx = Tx {
        inputs: vec![Input { amount: 100_001, ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_changed_current_script() {
    let tx = Tx {
        inputs: vec![Input { script: vec![0x52], ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_changed_output_amount() {
    let tx = Tx {
        outputs: vec![Output { amount: 98_999, ..Default::default() }, Output::fee(1_001)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_changed_output_script() {
    let tx = Tx {
        outputs: vec![Output { script: vec![0x53], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_added_output() {
    let tx = Tx {
        outputs: vec![Output::default(), Output::fee(1_000), Output::fee(0)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_confidential_output_when_signed_explicit() {
    let tx = Tx { edit: Some(confidential_a), ..Default::default() };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_changed_surjection_proof_alone() {
    let signed = Tx { edit: Some(confidential_a), ..Default::default() };
    let tx = Tx { edit: Some(confidential_b), ..Default::default() };
    spend().signed_tx(signed).tx(tx).rejects();
}

#[test]
fn rejects_added_annex() {
    let tx = Tx {
        inputs: vec![Input { annex: Some(vec![1, 2, 3]), ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_removed_annex() {
    let signed = Tx {
        inputs: vec![Input { annex: Some(vec![1, 2, 3]), ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(signed).tx(Tx::default()).rejects();
}

#[test]
fn rejects_changed_annex_contents() {
    let signed = Tx {
        inputs: vec![Input { annex: Some(vec![1, 2, 3]), ..Default::default() }],
        ..Default::default()
    };
    let tx = Tx {
        inputs: vec![Input { annex: Some(vec![1, 2, 4]), ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(signed).tx(tx).rejects();
}

#[test]
fn rejects_issuance_on_current_input() {
    let tx = Tx {
        inputs: vec![Input { issuance: Some(5), ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_issuance_on_other_input() {
    let base = two_inputs();
    let mut tx = two_inputs();
    tx.inputs[1].issuance = Some(7);
    spend().signed_tx(base).tx(tx).rejects();
}

#[test]
fn rejects_added_input_because_issuances_hash_covers_all_inputs() {
    let tx = two_inputs();
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}
