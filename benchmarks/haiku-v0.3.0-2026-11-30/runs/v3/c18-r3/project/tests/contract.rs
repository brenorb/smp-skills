mod common;

use common::{Env, Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::elements::{SurjectionProof, Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Independent model of H(G || G || BE32(V) || BE32(L) || E || inputs_hash ||
/// input_utxos_hash || output_hash(i) || BE32(i)), built from native jets.
/// `locktime` is the raw lock time the signer commits to.
fn indexed_digest(env: &Env, locktime: u32) -> [u8; 32] {
    let index_bytes = env.jet("current_index");
    let index = u32::from_be_bytes(index_bytes.clone().try_into().unwrap());
    let mut bytes = Vec::new();
    bytes.extend(env.jet("genesis_block_hash"));
    bytes.extend(env.jet("genesis_block_hash"));
    bytes.extend(env.jet("version"));
    bytes.extend(locktime.to_be_bytes());
    bytes.extend(env.jet("tap_env_hash"));
    bytes.extend(env.jet("inputs_hash"));
    bytes.extend(env.jet("input_utxos_hash"));
    bytes.extend(env.jet_at("output_hash", index).unwrap());
    bytes.extend(index_bytes);
    sha256(&bytes)
}

/// Spend whose signature (key @MSG1 = fixed key A) commits to the digest
/// computed over the signed transaction with the given raw lock time.
fn spend<'a>(locktime: u32) -> Spend<'a> {
    Spend::new(SOURCE)
        .witness("SIG", "@MSG1")
        .message(move |env: &Env| indexed_digest(env, locktime))
}

fn two_inputs(index: usize) -> Tx {
    let mut tx = Tx::default();
    tx.inputs.push(Input { txid: [9; 32], ..Default::default() });
    tx.index = index;
    tx
}

fn confidential_output(tx: &mut Transaction, _utxos: &mut Vec<ElementsUtxo>) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let point = |prefix: &str| hex::decode(format!("{prefix}{x}")).unwrap();
    tx.output[0].asset = confidential::Asset::from_commitment(&point("0a")).unwrap();
    tx.output[0].value = confidential::Value::from_commitment(&point("08")).unwrap();
    tx.output[0].nonce = confidential::Nonce::from_commitment(&point("02")).unwrap();
    let proof = [vec![1, 0, 1], vec![0x11; 64]].concat();
    tx.output[0].witness.surjection_proof = SurjectionProof::from_slice(&proof).unwrap();
}

fn confidential_output_other_surjection(tx: &mut Transaction, utxos: &mut Vec<ElementsUtxo>) {
    confidential_output(tx, utxos);
    let proof = [vec![1, 0, 1], vec![0x22; 64]].concat();
    tx.output[0].witness.surjection_proof = SurjectionProof::from_slice(&proof).unwrap();
}

fn confidential_output_other_nonce(tx: &mut Transaction, utxos: &mut Vec<ElementsUtxo>) {
    confidential_output(tx, utxos);
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let point = hex::decode(format!("03{x}")).unwrap();
    tx.output[0].nonce = confidential::Nonce::from_commitment(&point).unwrap();
}

// ---------- acceptance ----------

#[test]
fn accepts_default_transaction() {
    spend(0).accepts();
}

#[test]
fn accepts_nondefault_version_and_lock_time() {
    spend(5).tx(Tx { locktime: 5, version: 2, ..Default::default() }).accepts();
}

#[test]
fn accepts_on_second_input_with_other_input_present() {
    spend(0).tx(two_inputs(1)).accepts();
}

#[test]
fn accepts_when_other_output_changes() {
    let mut changed = Tx::default();
    changed.outputs[1] = Output::fee(999);
    spend(0).signed_tx(Tx::default()).tx(changed).accepts();
}

#[test]
fn accepts_when_surjection_proof_changes() {
    let changed = Tx { edit: Some(confidential_output_other_surjection), ..Default::default() };
    spend(0).signed_tx(Tx { edit: Some(confidential_output), ..Default::default() }).tx(changed).accepts();
}

#[test]
fn accepts_confidential_output_when_signed_over_it() {
    let base = Tx { edit: Some(confidential_output), ..Default::default() };
    spend(0).signed_tx(base.clone()).tx(base).accepts();
}

// ---------- rejection: committed fields ----------

#[test]
fn rejects_changed_lock_time() {
    spend(0).signed_tx(Tx::default()).tx(Tx { locktime: 5, ..Default::default() }).rejects();
}

#[test]
fn rejects_changed_version() {
    spend(0).signed_tx(Tx::default()).tx(Tx { version: 1, ..Default::default() }).rejects();
}

#[test]
fn rejects_changed_executing_index() {
    spend(0).signed_tx(two_inputs(0)).tx(two_inputs(1)).rejects();
}

#[test]
fn rejects_added_input() {
    spend(0).signed_tx(Tx::default()).tx(two_inputs(0)).rejects();
}

#[test]
fn rejects_changed_input_amount() {
    let mut changed = Tx::default();
    changed.inputs[0].amount = 99_999;
    spend(0).signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn rejects_changed_input_sequence() {
    let mut changed = Tx::default();
    changed.inputs[0].sequence = 7;
    spend(0).signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn rejects_changed_indexed_output_amount() {
    let mut changed = Tx::default();
    changed.outputs[0].amount = 98_000;
    spend(0).signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn rejects_changed_indexed_output_nonce() {
    let changed = Tx { edit: Some(confidential_output_other_nonce), ..Default::default() };
    spend(0).signed_tx(Tx { edit: Some(confidential_output), ..Default::default() }).tx(changed).rejects();
}

#[test]
fn rejects_missing_indexed_output() {
    spend(0).signed_tx(Tx::default()).tx(Tx { outputs: vec![], ..Default::default() }).rejects();
}

// ---------- rejection: signatures ----------

#[test]
fn rejects_signature_from_other_key() {
    Spend::new(SOURCE)
        .witness("SIG", "@MSG2")
        .message(|env: &Env| indexed_digest(env, 0))
        .rejects();
}

#[test]
fn rejects_invalid_signature() {
    Spend::new(SOURCE).witness("SIG", "@INVALID").rejects();
}

#[test]
fn rejects_ordinary_sig_all_signature() {
    // Ordinary sig_all_hash signature is not the required digest.
    Spend::new(SOURCE).witness("SIG", "@SIG1").rejects();
}
