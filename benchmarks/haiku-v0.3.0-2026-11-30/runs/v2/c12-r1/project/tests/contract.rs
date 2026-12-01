mod common;

use common::{Env, Input, Output, Spend, Tx, sha256};
use std::cell::Cell;

const SOURCE: &str = include_str!("../simf/contract.simf");
/// The literal from the request, as written in the source.
const TARGET: &str = "0xae3d019b30529c6044d2b3d7ee2e0ee5db51a7f05ed5db8f089cd5d455f1fc5d";

/// The request's commitment, assembled independently from environment jets in the specified
/// order: BE32(V) || BE32(L) || input_script_sigs_hash || BE32(num_inputs) ||
/// input_sequences_hash || BE32(num_outputs) || outputs_hash || BE32(i), then SHA-256.
/// L is the raw nLockTime of the transaction under test.
fn commitment(env: &Env, locktime: u32) -> [u8; 32] {
    let mut bytes = Vec::new();
    bytes.extend(env.jet("version"));
    bytes.extend(locktime.to_be_bytes());
    bytes.extend(env.jet("input_script_sigs_hash"));
    bytes.extend(env.jet("num_inputs"));
    bytes.extend(env.jet("input_sequences_hash"));
    bytes.extend(env.jet("num_outputs"));
    bytes.extend(env.jet("outputs_hash"));
    bytes.extend(env.jet("current_index"));
    assert_eq!(bytes.len(), 116);
    sha256(&bytes)
}

/// Commitment of `tx` as seen by its executing input. The fixture runs the message hook on the
/// signed environment before it checks the program, so the digest is captured there.
fn commitment_of(tx: &Tx) -> [u8; 32] {
    let out = Cell::new(None);
    let _ = Spend::new(SOURCE)
        .tx(tx.clone())
        .message(|env: &Env| {
            let digest = commitment(env, tx.locktime);
            out.set(Some(digest));
            digest
        })
        .run();
    out.get().expect("message hook ran")
}

/// The source with the request's literal replaced by the commitment of `committed`.
fn source_committing_to(committed: &Tx) -> String {
    assert!(SOURCE.contains(TARGET), "target literal not found in source");
    let digest = commitment_of(committed);
    SOURCE.replace(TARGET, &format!("0x{}", hex::encode(digest)))
}

/// Asserts that a source committing to `committed` accepts the transaction `executed`.
fn accepts_committed(committed: &Tx, executed: Tx) {
    let source = source_committing_to(committed);
    Spend::new(&source).tx(executed).accepts();
}

/// Asserts that a source committing to `committed` rejects the transaction `executed`.
fn rejects_committed(committed: &Tx, executed: Tx) {
    let source = source_committing_to(committed);
    Spend::new(&source).tx(executed).rejects();
}

fn two_inputs() -> Tx {
    Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], sequence: 0xffff_fffd, ..Default::default() }],
        index: 1,
        ..Default::default()
    }
}

// ---- The literal itself -------------------------------------------------------------------

#[test]
fn request_literal_rejects_default_transaction() {
    // The literal is not the commitment of the default transaction, so the program rejects it.
    Spend::new(SOURCE).tx(Tx::default()).rejects();
}

// ---- Acceptance with the commitment substituted for the literal ---------------------------

#[test]
fn committed_default_transaction_accepts() {
    accepts_committed(&Tx::default(), Tx::default());
}

#[test]
fn committed_nonzero_locktime_accepts() {
    let tx = Tx::locktime(500_000);
    accepts_committed(&tx, tx.clone());
}

#[test]
fn committed_timestamp_locktime_accepts() {
    let tx = Tx::locktime(1_700_000_000);
    accepts_committed(&tx, tx.clone());
}

#[test]
fn committed_final_sequence_accepts() {
    let tx = Tx::sequence(0xffff_ffff);
    accepts_committed(&tx, tx.clone());
}

#[test]
fn committed_version_one_accepts() {
    let tx = Tx { version: 1, ..Default::default() };
    accepts_committed(&tx, tx.clone());
}

#[test]
fn committed_two_inputs_at_index_one_accepts() {
    let tx = two_inputs();
    accepts_committed(&tx, tx.clone());
}

#[test]
fn committed_three_outputs_accepts() {
    let tx = Tx {
        outputs: vec![Output::default(), Output { amount: 500, ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    accepts_committed(&tx, tx.clone());
}

// ---- Rejection: each committed field changed in the executed transaction ------------------

#[test]
fn changed_version_rejects() {
    let base = Tx::default();
    rejects_committed(&base, Tx { version: 3, ..Default::default() });
}

#[test]
fn changed_raw_locktime_rejects() {
    let base = Tx::default();
    rejects_committed(&base, Tx { locktime: 1, ..Default::default() });
}

#[test]
fn changed_locktime_with_nonfinal_sequence_rejects() {
    let base = Tx::locktime(500_000);
    rejects_committed(&base, Tx::locktime(500_001));
}

#[test]
fn changed_script_sig_rejects() {
    let base = Tx::default();
    let mut tx = Tx::default();
    tx.inputs[0].script_sig = vec![0x01, 0x02];
    rejects_committed(&base, tx);
}

#[test]
fn changed_sequence_rejects() {
    let base = Tx::default();
    rejects_committed(&base, Tx::sequence(0xffff_fffd));
}

#[test]
fn extra_input_rejects() {
    let base = Tx::default();
    rejects_committed(&base, two_inputs());
}

#[test]
fn changed_output_amount_rejects() {
    let base = Tx::default();
    let tx = Tx { outputs: vec![Output { amount: 98_999, ..Default::default() }, Output::fee(1_001)], ..Default::default() };
    rejects_committed(&base, tx);
}

#[test]
fn changed_output_script_rejects() {
    let base = Tx::default();
    let tx = Tx { outputs: vec![Output { script: vec![0x53], ..Default::default() }, Output::fee(1_000)], ..Default::default() };
    rejects_committed(&base, tx);
}

#[test]
fn extra_output_rejects() {
    let base = Tx::default();
    let tx = Tx {
        outputs: vec![Output::default(), Output { amount: 1, ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    rejects_committed(&base, tx);
}

#[test]
fn executing_a_different_index_rejects() {
    let base = two_inputs();
    rejects_committed(&base, Tx { index: 0, ..two_inputs() });
}

// ---- Acceptance when fields outside the commitment change ---------------------------------

#[test]
fn input_outpoint_change_accepts() {
    // The commitment covers script sigs and sequences, not the spent outpoint.
    let base = Tx::default();
    let mut tx = Tx::default();
    tx.inputs[0].txid = [7; 32];
    tx.inputs[0].vout = 3;
    accepts_committed(&base, tx);
}

#[test]
fn input_annex_change_accepts() {
    // The annex is not one of the committed fields.
    let base = Tx::default();
    let mut tx = Tx::default();
    tx.inputs[0].annex = Some(vec![0xaa, 0xbb]);
    accepts_committed(&base, tx);
}

#[test]
fn genesis_change_accepts() {
    // The genesis hash is not among the committed fields.
    let base = Tx::default();
    accepts_committed(&base, Tx { genesis: [0x11; 32], ..Default::default() });
}
