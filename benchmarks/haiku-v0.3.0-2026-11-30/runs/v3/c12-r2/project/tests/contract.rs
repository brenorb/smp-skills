mod common;
use common::{Env, Input, Output, Spend, Tx, sha256};
use std::cell::Cell;

const SOURCE: &str = include_str!("../simf/contract.simf");
/// The literal the request fixes. Its preimage transaction is unknown, so acceptance tests
/// substitute the digest the spec yields for a chosen transaction into a copy of the source.
const TARGET: &str = "0xae3d019b30529c6044d2b3d7ee2e0ee5db51a7f05ed5db8f089cd5d455f1fc5d";
/// Key A, used only as the internal key, which the commitment does not cover.
const KEY_A: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";

/// The specification, computed from native environment jets rather than from the contract:
/// H(BE32(V) || BE32(L) || input_script_sigs_hash || BE32(num_inputs)
///   || input_sequences_hash || BE32(num_outputs) || outputs_hash || BE32(i)).
fn spec_digest(env: &Env) -> [u8; 32] {
    let mut bytes = Vec::new();
    bytes.extend(env.jet("version"));
    bytes.extend(env.jet("lock_time"));
    bytes.extend(env.jet("input_script_sigs_hash"));
    bytes.extend(env.jet("num_inputs"));
    bytes.extend(env.jet("input_sequences_hash"));
    bytes.extend(env.jet("num_outputs"));
    bytes.extend(env.jet("outputs_hash"));
    bytes.extend(env.jet("current_index"));
    sha256(&bytes)
}

/// The literal the spec requires for `tx`. The run is expected to reject (the target literal is
/// not this digest); the digest is captured from the environment before execution.
fn spec_literal(tx: &Tx) -> String {
    let captured = Cell::new([0u8; 32]);
    let result = Spend::new(SOURCE)
        .tx(tx.clone())
        .message(|env| {
            let digest = spec_digest(env);
            captured.set(digest);
            digest
        })
        .run();
    assert!(result.is_err(), "the unmodified target literal must not accept");
    format!("0x{}", hex::encode(captured.get()))
}

/// Source whose commitment equals the spec digest of `base`.
fn source_for(base: &Tx) -> String {
    SOURCE.replace(TARGET, &spec_literal(base))
}

/// Two inputs; the second has a distinct outpoint.
fn two_inputs() -> Tx {
    Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    }
}

#[test]
fn default_transaction_accepts_with_its_spec_digest() {
    let base = Tx::default();
    Spend::new(&source_for(&base)).tx(base).accepts();
}

#[test]
fn two_input_transaction_accepts_at_index_zero() {
    let base = two_inputs();
    Spend::new(&source_for(&base)).tx(base).accepts();
}

#[test]
fn two_input_transaction_accepts_at_index_one() {
    let base = Tx { index: 1, ..two_inputs() };
    Spend::new(&source_for(&base)).tx(base).accepts();
}

#[test]
fn target_literal_rejects_default_transaction() {
    // Without a preimage for TARGET, the unmodified source must reject the default transaction.
    Spend::new(SOURCE).rejects();
}

#[test]
fn version_is_committed() {
    let base = Tx::default();
    let src = source_for(&base);
    Spend::new(&src).tx(Tx { version: 1, ..base.clone() }).rejects();
    Spend::new(&src).tx(Tx { version: 3, ..base }).rejects();
}

#[test]
fn raw_lock_time_is_committed() {
    let base = Tx::default();
    let src = source_for(&base);
    Spend::new(&src).tx(Tx { locktime: 1, ..base.clone() }).rejects();
    Spend::new(&src).tx(Tx { locktime: 500_000_000, ..base }).rejects();
}

#[test]
fn input_count_is_committed() {
    let base = Tx::default();
    Spend::new(&source_for(&base)).tx(two_inputs()).rejects();
}

#[test]
fn input_sequence_is_committed() {
    let base = Tx::default();
    let mut changed = base.clone();
    changed.inputs[0].sequence = 0xffff_fffd;
    Spend::new(&source_for(&base)).tx(changed).rejects();
}

#[test]
fn input_script_sig_is_committed() {
    let base = Tx::default();
    let mut changed = base.clone();
    changed.inputs[0].script_sig = vec![1, 2, 3];
    Spend::new(&source_for(&base)).tx(changed).rejects();
}

#[test]
fn output_count_is_committed() {
    let base = Tx::default();
    let mut changed = base.clone();
    changed.outputs.push(Output::fee(1));
    Spend::new(&source_for(&base)).tx(changed).rejects();
}

#[test]
fn output_amount_is_committed() {
    let base = Tx::default();
    let mut changed = base.clone();
    changed.outputs[0].amount = 98_000;
    changed.outputs[1].amount = 2_000;
    Spend::new(&source_for(&base)).tx(changed).rejects();
}

#[test]
fn output_script_is_committed() {
    let base = Tx::default();
    let mut changed = base.clone();
    changed.outputs[0].script = vec![0x53];
    Spend::new(&source_for(&base)).tx(changed).rejects();
}

#[test]
fn executing_index_is_committed() {
    let base = two_inputs();
    Spend::new(&source_for(&base)).tx(Tx { index: 1, ..base }).rejects();
}

#[test]
fn fields_outside_the_commitment_do_not_affect_acceptance() {
    // Outpoints, spent UTXO amount/asset/script, genesis hash and internal key are not part of
    // the specified digest, so changing them must not change the outcome.
    let base = Tx::default();
    let src = source_for(&base);

    let mut outpoint = base.clone();
    outpoint.inputs[0].txid = [7; 32];
    outpoint.inputs[0].vout = 3;
    Spend::new(&src).tx(outpoint).accepts();

    let mut utxo = base.clone();
    utxo.inputs[0].amount = 50_000;
    utxo.inputs[0].asset = [2; 32];
    utxo.inputs[0].script = vec![0x52];
    Spend::new(&src).tx(utxo).accepts();

    let genesis = Tx { genesis: [5; 32], internal_key: KEY_A, ..base.clone() };
    Spend::new(&src).tx(genesis).accepts();

    let other_input = Tx {
        inputs: vec![
            Input::default(),
            Input { txid: [9; 32], amount: 1, script: vec![0x53], ..Default::default() },
        ],
        ..base
    };
    // Changing another input's UTXO data must not matter, but the input count does; use a
    // source committed to the two-input transaction with the same sequences and script sigs.
    Spend::new(&source_for(&other_input)).tx(other_input.clone()).accepts();
    let mut other_utxo = other_input.clone();
    other_utxo.inputs[1].amount = 77_777;
    Spend::new(&source_for(&other_input)).tx(other_utxo).accepts();
}
