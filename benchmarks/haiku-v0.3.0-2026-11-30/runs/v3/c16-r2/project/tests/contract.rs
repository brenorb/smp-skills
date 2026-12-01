//! Execution tests for simf/contract.simf: fixed key A signs
//! H(G || G || BE32(V) || BE32(L) || E || BE32(seq) || annex_enc || outputs_hash
//!   || issuances_hash || output_surjection_proofs_hash).
mod common;

use common::{Env, Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::elements::{SurjectionProof, Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Expected digest, rebuilt independently from native jets of the signed transaction.
fn digest(env: &Env) -> [u8; 32] {
    let mut b = Vec::new();
    b.extend(env.jet("genesis_block_hash"));
    b.extend(env.jet("genesis_block_hash"));
    b.extend(env.jet("version"));
    b.extend(env.jet("lock_time"));
    b.extend(env.jet("tap_env_hash"));
    b.extend(env.jet("current_sequence"));
    match env.jet_option("current_annex_hash") {
        None => b.push(0),
        Some(hash) => {
            b.push(1);
            b.extend(hash)
        }
    }
    b.extend(env.jet("outputs_hash"));
    b.extend(env.jet("issuances_hash"));
    b.extend(env.jet("output_surjection_proofs_hash"));
    sha256(&b)
}

/// Spend signed by key A (@MSG1) over the expected digest.
fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("SIG", "@MSG1").message(digest)
}

/// Two inputs, both default. Used where adding a second input must not matter
/// (other-input fields are uncommitted) or must matter (issuances_hash covers all inputs).
fn two_inputs() -> Tx {
    Tx { inputs: vec![Input::default(), Input::default()], ..Default::default() }
}

/// Confidential first output with a chosen surjection proof byte. Commitments are fixed.
fn confidential(tx: &mut Transaction, proof: u8) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let point = |prefix: &str| hex::decode(format!("{prefix}{x}")).unwrap();
    tx.output[0].asset = confidential::Asset::from_commitment(&point("0a")).unwrap();
    tx.output[0].value = confidential::Value::from_commitment(&point("08")).unwrap();
    tx.output[0].nonce = confidential::Nonce::from_commitment(&point("02")).unwrap();
    let proof = [vec![1, 0, 1], vec![proof; 64]].concat();
    tx.output[0].witness.surjection_proof = SurjectionProof::from_slice(&proof).unwrap();
}
fn confidential_proof_a(tx: &mut Transaction, _utxos: &mut Vec<ElementsUtxo>) {
    confidential(tx, 0x11)
}
fn confidential_proof_b(tx: &mut Transaction, _utxos: &mut Vec<ElementsUtxo>) {
    confidential(tx, 0x22)
}

// ---------- acceptance ----------

#[test]
fn key_a_signature_over_digest_accepts() {
    spend().accepts();
}

#[test]
fn accepts_with_nonfinal_locktime() {
    spend().tx(Tx::locktime(1_000)).signed_tx(Tx::locktime(1_000)).accepts();
}

#[test]
fn accepts_with_time_locktime() {
    spend().tx(Tx::locktime(500_000_001)).signed_tx(Tx::locktime(500_000_001)).accepts();
}

#[test]
fn accepts_with_annex_on_current_input() {
    let annexed = Tx { inputs: vec![Input { annex: Some(vec![7, 8, 9]), ..Default::default() }], ..Default::default() };
    spend().signed_tx(annexed.clone()).tx(annexed).accepts();
}

#[test]
fn accepts_with_confidential_output_signed_identically() {
    let conf = Tx { edit: Some(confidential_proof_a), ..Default::default() };
    spend().tx(conf).accepts();
}

// ---------- signer / signature rejection ----------

#[test]
fn other_key_signature_rejects() {
    spend().witness("SIG", "@MSG2").rejects();
    spend().witness("SIG", "@MSG3").rejects();
}

#[test]
fn invalid_signature_rejects() {
    spend().witness("SIG", "@INVALID").rejects();
}

#[test]
fn key_a_sig_all_hash_signature_rejects() {
    // Key A signing the full sig_all_hash is a different message, not this digest.
    spend().witness("SIG", "@SIG1").rejects();
}

#[test]
fn missing_witness_is_not_a_program_rejection() {
    let failure = Spend::new(SOURCE).message(digest).run().expect_err("no witness supplied");
    assert_eq!(failure.stage, "satisfaction", "{}", failure.message);
}

// ---------- commitments that must be covered ----------

#[test]
fn sequence_of_current_input_is_committed() {
    spend().signed_tx(Tx::sequence(0xffff_fffe)).tx(Tx::sequence(0xffff_fffd)).rejects();
}

#[test]
fn outputs_are_committed() {
    let changed = Tx { outputs: vec![Output { amount: 98_999, ..Default::default() }, Output::fee(2_000)], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(changed).rejects();
    let script = Tx { outputs: vec![Output { script: vec![0x53], ..Default::default() }, Output::fee(1_000)], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(script).rejects();
}

#[test]
fn issuances_of_current_input_are_committed() {
    let issuing = Tx { inputs: vec![Input { issuance: Some(5), ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(issuing).rejects();
}

#[test]
fn adding_an_input_changes_issuances_hash_and_rejects() {
    // issuances_hash covers every input, including absence markers.
    spend().signed_tx(Tx::default()).tx(two_inputs()).rejects();
}

#[test]
fn surjection_proof_is_committed() {
    let proof_a = Tx { edit: Some(confidential_proof_a), ..Default::default() };
    let proof_b = Tx { edit: Some(confidential_proof_b), ..Default::default() };
    spend().signed_tx(proof_a).tx(proof_b).rejects();
}

#[test]
fn version_is_committed() {
    spend().signed_tx(Tx::default()).tx(Tx { version: 1, ..Default::default() }).rejects();
}

#[test]
fn raw_locktime_is_committed() {
    spend().signed_tx(Tx::default()).tx(Tx { locktime: 1, ..Default::default() }).rejects();
}

#[test]
fn genesis_hash_is_committed() {
    spend().signed_tx(Tx::default()).tx(Tx { genesis: [1; 32], ..Default::default() }).rejects();
}

#[test]
fn tap_environment_is_committed() {
    // tap_env_hash commits to the internal key, so a different key is a different environment.
    let other_key = Tx { internal_key: "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5", ..Default::default() };
    spend().signed_tx(Tx::default()).tx(other_key).rejects();
}

#[test]
fn annex_presence_is_committed() {
    let annexed = Tx { inputs: vec![Input { annex: Some(vec![7, 8, 9]), ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(annexed).rejects();
}

#[test]
fn annex_value_is_committed() {
    let a = Tx { inputs: vec![Input { annex: Some(vec![7, 8, 9]), ..Default::default() }], ..Default::default() };
    let b = Tx { inputs: vec![Input { annex: Some(vec![7, 8, 10]), ..Default::default() }], ..Default::default() };
    spend().signed_tx(a).tx(b).rejects();
}

// ---------- fields deliberately omitted from the digest ----------

#[test]
fn current_outpoint_is_not_committed() {
    let moved = Tx { inputs: vec![Input { txid: [9; 32], vout: 3, ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(moved).accepts();
}

#[test]
fn current_utxo_asset_and_amount_are_not_committed() {
    let spent = Tx { inputs: vec![Input { asset: [2; 32], amount: 123_456, ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(spent).accepts();
}

#[test]
fn current_utxo_script_is_not_committed() {
    let script = Tx { inputs: vec![Input { script: vec![0x52], ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(script).accepts();
}

#[test]
fn other_input_outpoint_and_sequence_are_not_committed() {
    let signed = two_inputs();
    let mut other = two_inputs();
    other.inputs[1].txid = [9; 32];
    other.inputs[1].vout = 7;
    other.inputs[1].sequence = 0;
    spend().signed_tx(signed).tx(other).accepts();
}

#[test]
fn current_index_is_not_committed() {
    // Two identical inputs: executing as index 1 instead of index 0 changes no committed field.
    let signed = two_inputs();
    let mut executed = two_inputs();
    executed.index = 1;
    spend().signed_tx(signed).tx(executed).accepts();
}

#[test]
fn other_input_annex_is_not_committed() {
    let signed = two_inputs();
    let mut executed = two_inputs();
    executed.inputs[1].annex = Some(vec![4, 4]);
    spend().signed_tx(signed).tx(executed).accepts();
}
