mod common;

use common::{Env, Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::elements::{self, RangeProof, SurjectionProof, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");

// Key A is the public key of test secret 1, so `@MSG1` signs with key A.
// `@MSG2` (key B) and `@SIG1` (signature over sig_all_hash) must be rejected.

/// Expected digest: H(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash
/// || output_hash(i) || BE32(i)), assembled from native jets of the signed transaction.
fn expected_message(env: &Env) -> [u8; 32] {
    let index = env.jet("current_index");
    let index_value = u32::from_be_bytes(index.as_slice().try_into().unwrap());
    let mut bytes = Vec::new();
    bytes.extend(env.jet("genesis_block_hash"));
    bytes.extend(env.jet("genesis_block_hash"));
    bytes.extend(env.jet("version"));
    bytes.extend(env.jet("lock_time"));
    bytes.extend(env.jet("tap_env_hash"));
    bytes.extend(env.jet("inputs_hash"));
    bytes.extend(env.jet("input_utxos_hash"));
    bytes.extend(env.jet_at("output_hash", index_value).expect("indexed output exists"));
    bytes.extend(index);
    sha256(&bytes)
}

/// Key A signs the expected digest of the signed transaction.
fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("SIG", "@MSG1").message(expected_message)
}

fn two_inputs() -> Vec<Input> {
    vec![Input::default(), Input { txid: [9; 32], ..Default::default() }]
}

// ---- Confidential output edits (commitments and proofs only need the right format) ----
// Only the empty range proof parses offline, so the range proof cannot be varied here.

fn point(prefix: &str) -> Vec<u8> {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    hex::decode(format!("{prefix}{x}")).unwrap()
}

fn set_confidential_fields(tx: &mut elements::Transaction, value_prefix: &str, nonce_prefix: &str) {
    tx.output[0].asset = confidential::Asset::from_commitment(&point("0a")).unwrap();
    tx.output[0].value = confidential::Value::from_commitment(&point(value_prefix)).unwrap();
    tx.output[0].nonce = confidential::Nonce::from_commitment(&point(nonce_prefix)).unwrap();
    tx.output[0].witness.rangeproof = RangeProof::from_slice(&[]).unwrap();
}

fn surjection(byte: u8) -> SurjectionProof {
    let proof = [vec![1, 0, 1], vec![byte; 64]].concat();
    SurjectionProof::from_slice(&proof).unwrap()
}

fn conf_base(tx: &mut elements::Transaction, _: &mut Vec<ElementsUtxo>) {
    set_confidential_fields(tx, "08", "02");
    tx.output[0].witness.surjection_proof = surjection(0x11);
}

fn conf_other_surjection(tx: &mut elements::Transaction, _: &mut Vec<ElementsUtxo>) {
    set_confidential_fields(tx, "08", "02");
    tx.output[0].witness.surjection_proof = surjection(0x12);
}

fn conf_other_nonce(tx: &mut elements::Transaction, _: &mut Vec<ElementsUtxo>) {
    set_confidential_fields(tx, "08", "03");
    tx.output[0].witness.surjection_proof = surjection(0x11);
}

fn conf_other_value(tx: &mut elements::Transaction, _: &mut Vec<ElementsUtxo>) {
    set_confidential_fields(tx, "09", "02");
    tx.output[0].witness.surjection_proof = surjection(0x11);
}

// ---- Acceptance ----

#[test]
fn key_a_accepts_default_spend() {
    spend().accepts();
}

#[test]
fn key_a_accepts_at_later_input_index() {
    spend().tx(Tx { inputs: two_inputs(), index: 1, ..Default::default() }).accepts();
}

#[test]
fn key_a_accepts_with_extra_outputs_and_locktime() {
    let tx = Tx {
        outputs: vec![
            Output::default(),
            Output { amount: 5, script: vec![0x53], ..Default::default() },
            Output::fee(1_000),
        ],
        locktime: 600_000_000,
        ..Default::default()
    };
    spend().tx(tx).accepts();
}

#[test]
fn key_a_accepts_when_other_output_changes() {
    // Other outputs are not committed: only output_hash(0) and the rest of the digest matter.
    let changed = Tx {
        outputs: vec![Output::default(), Output::fee(2_000)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(changed).accepts();
}

#[test]
fn key_a_accepts_when_extra_output_is_appended() {
    let appended = Tx {
        outputs: vec![Output::default(), Output::fee(1_000), Output { amount: 7, script: vec![0x54], ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(appended).accepts();
}

#[test]
fn key_a_accepts_when_surjection_proof_changes() {
    // Output surjection proofs are not committed.
    let changed = Tx { edit: Some(conf_other_surjection), ..Default::default() };
    spend().signed_tx(Tx { edit: Some(conf_base), ..Default::default() }).tx(changed).accepts();
}

#[test]
fn key_a_accepts_confidential_base_spend() {
    spend().tx(Tx { edit: Some(conf_base), ..Default::default() }).accepts();
}

// ---- Rejection: wrong key, invalid signatures ----

#[test]
fn key_b_signature_rejected() {
    spend().witness("SIG", "@MSG2").rejects();
}

#[test]
fn invalid_signature_rejected() {
    spend().witness("SIG", "@INVALID").rejects();
}

#[test]
fn signature_over_sig_all_hash_rejected() {
    spend().witness("SIG", "@SIG1").rejects();
}

#[test]
fn missing_indexed_output_rejected() {
    // Index 1 exists but only one output does; unwrap must reject.
    let tx = Tx { inputs: two_inputs(), index: 1, outputs: vec![Output::default()], ..Default::default() };
    Spend::new(SOURCE).witness("SIG", "@MSG1").message(|_| [0; 32]).tx(tx).rejects();
}

#[test]
fn no_outputs_rejected() {
    let tx = Tx { outputs: vec![], ..Default::default() };
    Spend::new(SOURCE).witness("SIG", "@MSG1").message(|_| [0; 32]).tx(tx).rejects();
}

// ---- Rejection: each committed field changes the digest ----

#[test]
fn indexed_output_amount_is_committed() {
    let changed = Tx {
        outputs: vec![Output { amount: 98_999, ..Default::default() }, Output::fee(1_001)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn indexed_output_script_is_committed() {
    let changed = Tx {
        outputs: vec![Output { script: vec![0x53], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn indexed_output_asset_is_committed() {
    let changed = Tx {
        outputs: vec![Output { asset: [2; 32], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn indexed_output_nonce_is_committed() {
    let changed = Tx { edit: Some(conf_other_nonce), ..Default::default() };
    spend().signed_tx(Tx { edit: Some(conf_base), ..Default::default() }).tx(changed).rejects();
}

#[test]
fn indexed_output_value_commitment_is_committed() {
    let changed = Tx { edit: Some(conf_other_value), ..Default::default() };
    spend().signed_tx(Tx { edit: Some(conf_base), ..Default::default() }).tx(changed).rejects();
}

#[test]
fn input_sequence_is_committed() {
    let changed = Tx { inputs: vec![Input { sequence: 0xffff_fff0, ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn other_input_sequence_is_committed() {
    let base = Tx { inputs: two_inputs(), index: 0, ..Default::default() };
    let changed = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], sequence: 0xffff_fff0, ..Default::default() }],
        ..base.clone()
    };
    spend().signed_tx(base).tx(changed).rejects();
}

#[test]
fn added_input_is_committed() {
    let base = Tx::default();
    let more = Tx { inputs: two_inputs(), ..Default::default() };
    spend().signed_tx(base).tx(more).rejects();
}

#[test]
fn other_input_outpoint_is_committed() {
    let changed = Tx { inputs: vec![Input { txid: [8; 32], ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn input_utxo_amount_is_committed() {
    let changed = Tx { inputs: vec![Input { amount: 100_001, ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn input_utxo_script_is_committed() {
    let changed = Tx { inputs: vec![Input { script: vec![0x52], ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn version_is_committed() {
    let changed = Tx { version: 1, ..Default::default() };
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn locktime_is_committed() {
    let changed = Tx { locktime: 5, ..Default::default() };
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn genesis_hash_is_committed() {
    let changed = Tx { genesis: [1; 32], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn tap_env_internal_key_is_committed() {
    let changed = Tx {
        internal_key: "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5",
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn current_index_is_committed() {
    let base = Tx { inputs: two_inputs(), index: 0, ..Default::default() };
    let moved = Tx { inputs: two_inputs(), index: 1, ..Default::default() };
    spend().signed_tx(base).tx(moved).rejects();
}
