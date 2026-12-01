mod common;

use common::{Env, Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::elements::{SurjectionProof, Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");
/// Internal key C from the request, used as an alternative tap internal key.
const KEY_C: &str = "f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9";

/// Independent reconstruction of H(G || G || BE32(V) || BE32(L) || E || BE32(seq) || annex_encoding
/// || outputs_hash || issuances_hash || output_surjection_proofs_hash), from native jets.
/// `twice` = false drops the second G; `swap_tail` = true swaps outputs and issuances.
fn digest_with(env: &Env, twice: bool, swap_tail: bool) -> [u8; 32] {
    let mut bytes = env.jet("genesis_block_hash");
    if twice {
        bytes.extend(env.jet("genesis_block_hash"));
    }
    bytes.extend(env.jet("version"));
    bytes.extend(env.jet("lock_time"));
    bytes.extend(env.jet("tap_env_hash"));
    bytes.extend(env.jet("current_sequence"));
    match env.jet_option("current_annex_hash") {
        None => bytes.push(0),
        Some(hash) => {
            bytes.push(1);
            bytes.extend(hash);
        }
    }
    let (first, second) = if swap_tail {
        ("issuances_hash", "outputs_hash")
    } else {
        ("outputs_hash", "issuances_hash")
    };
    bytes.extend(env.jet(first));
    bytes.extend(env.jet(second));
    bytes.extend(env.jet("output_surjection_proofs_hash"));
    sha256(&bytes)
}

fn digest(env: &Env) -> [u8; 32] {
    digest_with(env, true, false)
}

/// Key A (secret 1) signs the custom digest.
fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("SIG", "@MSG1").message(digest)
}

fn one_input(input: Input) -> Tx {
    Tx { inputs: vec![input], ..Default::default() }
}

fn set_confidential(tx: &mut Transaction, proof_byte: u8) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let point = |prefix: &str| hex::decode(format!("{prefix}{x}")).unwrap();
    tx.output[0].asset = confidential::Asset::from_commitment(&point("0a")).unwrap();
    tx.output[0].value = confidential::Value::from_commitment(&point("08")).unwrap();
    tx.output[0].nonce = confidential::Nonce::from_commitment(&point("02")).unwrap();
    let proof = [vec![1, 0, 1], vec![proof_byte; 64]].concat();
    tx.output[0].witness.surjection_proof = SurjectionProof::from_slice(&proof).unwrap();
}

fn confidential_a(tx: &mut Transaction, _utxos: &mut Vec<ElementsUtxo>) {
    set_confidential(tx, 0x11);
}

fn confidential_b(tx: &mut Transaction, _utxos: &mut Vec<ElementsUtxo>) {
    set_confidential(tx, 0x22);
}

// ---------- acceptance: the signed transaction is the executed transaction ----------

#[test]
fn accepts_default_spend() {
    spend().accepts();
}

#[test]
fn accepts_various_sequences() {
    for sequence in [0, 1, 0xffff_fffd, 0xffff_fffe, 0xffff_ffff] {
        spend().tx(Tx::sequence(sequence)).accepts();
    }
}

#[test]
fn accepts_nonzero_locktimes() {
    spend().tx(Tx::locktime(100)).accepts();
    spend().tx(Tx::locktime(500_000_001)).accepts();
}

#[test]
fn accepts_with_annex() {
    spend().tx(one_input(Input { annex: Some(vec![0xde, 0xad]), ..Default::default() })).accepts();
}

#[test]
fn accepts_with_issuance_on_current_input() {
    spend().tx(one_input(Input { issuance: Some(5), ..Default::default() })).accepts();
}

#[test]
fn accepts_second_input_as_executing_input() {
    let tx = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        index: 1,
        ..Default::default()
    };
    spend().tx(tx).accepts();
}

#[test]
fn accepts_version_one() {
    spend().tx(Tx { version: 1, ..Default::default() }).accepts();
}

#[test]
fn accepts_confidential_output_when_signed_identically() {
    spend().tx(Tx { edit: Some(confidential_a), ..Default::default() }).accepts();
}

// ---------- uncommitted fields: changing them must still accept ----------

#[test]
fn current_outpoint_is_not_committed() {
    let changed = one_input(Input { txid: [9; 32], vout: 7, ..Default::default() });
    spend().signed_tx(Tx::default()).tx(changed).accepts();
}

#[test]
fn current_utxo_asset_amount_script_are_not_committed() {
    let changed = one_input(Input {
        asset: [2; 32],
        amount: 7,
        script: vec![0x53],
        ..Default::default()
    });
    spend().signed_tx(Tx::default()).tx(changed).accepts();
}

#[test]
fn other_input_outpoint_and_utxo_are_not_committed() {
    let base = Tx {
        inputs: vec![Input::default(), Input { txid: [3; 32], ..Default::default() }],
        ..Default::default()
    };
    let changed = Tx {
        inputs: vec![
            Input::default(),
            Input { txid: [4; 32], vout: 2, amount: 5, script: vec![0x54], ..Default::default() },
        ],
        ..Default::default()
    };
    spend().signed_tx(base).tx(changed).accepts();
}

#[test]
fn other_input_sequence_is_not_committed() {
    let base = Tx {
        inputs: vec![Input::default(), Input { sequence: 0xffff_ffff, ..Default::default() }],
        ..Default::default()
    };
    let changed = Tx {
        inputs: vec![Input::default(), Input { sequence: 5, ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(base).tx(changed).accepts();
}

// ---------- committed fields: changing them must reject ----------

#[test]
fn current_sequence_is_committed() {
    spend()
        .signed_tx(Tx::sequence(0xffff_fffe))
        .tx(Tx::sequence(0xffff_fffd))
        .rejects();
}

#[test]
fn annex_presence_is_committed() {
    let annexed = one_input(Input { annex: Some(vec![1]), ..Default::default() });
    spend().signed_tx(Tx::default()).tx(annexed).rejects();
}

#[test]
fn annex_content_is_committed() {
    let signed = one_input(Input { annex: Some(vec![1]), ..Default::default() });
    let changed = one_input(Input { annex: Some(vec![2]), ..Default::default() });
    spend().signed_tx(signed).tx(changed).rejects();
}

#[test]
fn outputs_amounts_are_committed() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn output_scripts_are_committed() {
    let changed = Tx {
        outputs: vec![Output { script: vec![0x53], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn issuances_are_committed() {
    let changed = one_input(Input { issuance: Some(5), ..Default::default() });
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn added_input_changes_issuances_hash() {
    let more = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(more).rejects();
}

#[test]
fn surjection_proofs_are_committed() {
    let signed = Tx { edit: Some(confidential_a), ..Default::default() };
    let changed = Tx { edit: Some(confidential_b), ..Default::default() };
    spend().signed_tx(signed).tx(changed).rejects();
}

#[test]
fn version_is_committed() {
    spend().signed_tx(Tx::default()).tx(Tx { version: 1, ..Default::default() }).rejects();
}

#[test]
fn lock_time_is_committed() {
    spend().signed_tx(Tx::default()).tx(Tx::locktime(7)).rejects();
}

#[test]
fn genesis_hash_is_committed() {
    spend().signed_tx(Tx::default()).tx(Tx { genesis: [1; 32], ..Default::default() }).rejects();
}

#[test]
fn tap_environment_internal_key_is_committed() {
    spend().signed_tx(Tx::default()).tx(Tx { internal_key: KEY_C, ..Default::default() }).rejects();
}

// ---------- authorization ----------

#[test]
fn other_key_signature_is_rejected() {
    spend().witness("SIG", "@MSG2").rejects();
}

#[test]
fn invalid_signature_is_rejected() {
    spend().witness("SIG", "@INVALID").rejects();
}

#[test]
fn sig_all_hash_signature_by_key_a_is_rejected() {
    spend().witness("SIG", "@SIG1").rejects();
}

#[test]
fn digest_without_second_genesis_is_rejected() {
    spend().message(|env| digest_with(env, false, false)).rejects();
}

#[test]
fn digest_with_swapped_outputs_and_issuances_is_rejected() {
    spend().message(|env| digest_with(env, true, true)).rejects();
}
