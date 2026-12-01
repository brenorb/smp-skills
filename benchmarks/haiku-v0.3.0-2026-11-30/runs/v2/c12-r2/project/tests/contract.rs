mod common;
use common::{Env, Input, Output, Spend, Tx, sha256};
use std::cell::Cell;

const SOURCE: &str = include_str!("../simf/contract.simf");
/// The literal fixed by the request, exactly as it appears in the source.
const LITERAL: &str = "0xae3d019b30529c6044d2b3d7ee2e0ee5db51a7f05ed5db8f089cd5d455f1fc5d";

/// Reconstructs the committed preimage from native jets, independently of the contract:
/// BE32(V) || BE32(L) || input_script_sigs_hash || BE32(num_inputs) || input_sequences_hash
/// || BE32(num_outputs) || outputs_hash || BE32(i). Returns H of it.
fn commitment(env: &Env) -> [u8; 32] {
    let mut bytes = vec![];
    for name in [
        "version",
        "lock_time",
        "input_script_sigs_hash",
        "num_inputs",
        "input_sequences_hash",
        "num_outputs",
        "outputs_hash",
        "current_index",
    ] {
        bytes.extend(env.jet(name));
    }
    assert_eq!(bytes.len(), 116, "preimage must be 116 bytes");
    sha256(&bytes)
}

/// Commitment that the environment of `tx` yields. The program is run only up to the digest
/// callback; the callback records the value and the run's outcome is ignored.
fn digest_of(tx: &Tx) -> [u8; 32] {
    let cell = Cell::new([0u8; 32]);
    let _ = Spend::new(SOURCE)
        .tx(tx.clone())
        .message(|env| {
            cell.set(commitment(env));
            [0; 32]
        })
        .run();
    cell.get()
}

/// The contract source with its fixed literal replaced by the commitment of `base`.
/// Only the literal changes; the rest of the program is the shipped source.
fn committed_to(base: &Tx) -> String {
    let digest = digest_of(base);
    let replaced = SOURCE.replace(LITERAL, &format!("0x{}", hex::encode(digest)));
    assert_ne!(replaced, SOURCE, "literal not found in source");
    replaced
}

/// Accepts when `tx` is the transaction the (substituted) commitment was computed from.
fn accepts_own_commitment(tx: Tx) {
    let source = committed_to(&tx);
    Spend::new(&source).tx(tx).accepts();
}

/// Rejects `tx` when the source is committed to `base`.
fn rejects_against(base: &Tx, tx: Tx) {
    let source = committed_to(base);
    Spend::new(&source).tx(tx).rejects();
}

fn with(base: &Tx, edit: impl FnOnce(&mut Tx)) -> Tx {
    let mut tx = base.clone();
    edit(&mut tx);
    tx
}

/// Two inputs, three outputs, executing input 1, version 1, a timestamp-range raw lock time.
fn multi() -> Tx {
    Tx {
        version: 1,
        locktime: 500_000_123,
        inputs: vec![
            Input { script_sig: vec![0xaa], ..Default::default() },
            Input {
                txid: [0x0b; 32],
                vout: 3,
                sequence: 0x0000_0010,
                amount: 7_000,
                script_sig: vec![0xbb, 0xcc],
                ..Default::default()
            },
        ],
        outputs: vec![
            Output::default(),
            Output { amount: 5_000, script: vec![0x53], ..Default::default() },
            Output::fee(1_000),
        ],
        index: 1,
        ..Default::default()
    }
}

// ---------------------------------------------------------------------------------------------
// The shipped literal itself.
// ---------------------------------------------------------------------------------------------

#[test]
fn shipped_literal_rejects_default_transaction() {
    // The literal is fixed by the request and no transaction in these tests hashes to it.
    // The shipped program must therefore reject ordinary test transactions.
    Spend::new(SOURCE).tx(Tx::default()).rejects();
}

#[test]
fn shipped_literal_rejects_multi_transaction() {
    Spend::new(SOURCE).tx(multi()).rejects();
}

// ---------------------------------------------------------------------------------------------
// Acceptance: the program accepts when the environment hashes to the committed value.
// ---------------------------------------------------------------------------------------------

#[test]
fn accepts_default_transaction_with_its_commitment() {
    accepts_own_commitment(Tx::default());
}

#[test]
fn accepts_multi_input_output_transaction_with_its_commitment() {
    accepts_own_commitment(multi());
}

#[test]
fn accepts_index_zero_and_index_one_separately() {
    accepts_own_commitment(with(&multi(), |t| t.index = 0));
    accepts_own_commitment(with(&multi(), |t| t.index = 1));
}

#[test]
fn accepts_raw_lock_time_with_all_inputs_final() {
    // Raw L is committed even though final sequences make the effective lock zero.
    let base = Tx {
        locktime: 7,
        inputs: vec![Input { sequence: 0xffff_ffff, ..Default::default() }],
        ..Default::default()
    };
    accepts_own_commitment(base);
}

#[test]
fn accepts_timestamp_range_lock_time() {
    accepts_own_commitment(with(&Tx::default(), |t| {
        t.locktime = 500_000_000;
        t.inputs[0].sequence = 0xffff_fffe;
    }));
}

// ---------------------------------------------------------------------------------------------
// Rejection: every committed field, changed alone, breaks the commitment.
// ---------------------------------------------------------------------------------------------

#[test]
fn rejects_changed_version() {
    let base = multi();
    rejects_against(&base, with(&base, |t| t.version = 2));
    rejects_against(&base, with(&base, |t| t.version = 0));
}

#[test]
fn rejects_changed_raw_lock_time() {
    let base = multi();
    rejects_against(&base, with(&base, |t| t.locktime = 500_000_124));
    rejects_against(&base, with(&base, |t| t.locktime = 0));
    // Height/time boundary: the raw value matters even when it is one unit away.
    let height_base = with(&Tx::default(), |t| t.locktime = 499_999_999);
    rejects_against(&height_base, with(&height_base, |t| t.locktime = 500_000_000));
}

#[test]
fn rejects_raw_lock_time_change_when_inputs_final() {
    let base = Tx {
        locktime: 7,
        inputs: vec![Input { sequence: 0xffff_ffff, ..Default::default() }],
        ..Default::default()
    };
    rejects_against(&base, with(&base, |t| t.locktime = 0));
    rejects_against(&base, with(&base, |t| t.locktime = 8));
}

#[test]
fn rejects_changed_current_index() {
    let base = multi();
    rejects_against(&base, with(&base, |t| t.index = 0));
}

#[test]
fn rejects_added_input() {
    let base = multi();
    rejects_against(&base, with(&base, |t| t.inputs.push(Input::default())));
}

#[test]
fn rejects_removed_input() {
    let base = multi();
    rejects_against(&base, with(&base, |t| {
        t.inputs.pop();
        t.index = 0;
    }));
}

#[test]
fn rejects_changed_input_sequence() {
    let base = multi();
    rejects_against(&base, with(&base, |t| t.inputs[0].sequence = 0xffff_ffff));
    rejects_against(&base, with(&base, |t| t.inputs[1].sequence = 0x0000_0011));
}

#[test]
fn rejects_changed_input_script_sig() {
    let base = multi();
    rejects_against(&base, with(&base, |t| t.inputs[0].script_sig = vec![0xaa, 0x01]));
    rejects_against(&base, with(&base, |t| t.inputs[1].script_sig = vec![]));
}

#[test]
fn rejects_added_output() {
    let base = multi();
    rejects_against(&base, with(&base, |t| t.outputs.push(Output::fee(1))));
}

#[test]
fn rejects_removed_output() {
    let base = multi();
    rejects_against(&base, with(&base, |t| {
        t.outputs.pop();
    }));
}

#[test]
fn rejects_changed_output_amount() {
    let base = multi();
    rejects_against(&base, with(&base, |t| t.outputs[1].amount = 5_001));
}

#[test]
fn rejects_changed_output_script() {
    let base = multi();
    rejects_against(&base, with(&base, |t| t.outputs[0].script = vec![0x54]));
}

#[test]
fn rejects_changed_output_asset() {
    let base = multi();
    rejects_against(&base, with(&base, |t| t.outputs[2].asset = [2; 32]));
}

#[test]
fn rejects_reordered_outputs() {
    let base = multi();
    rejects_against(&base, with(&base, |t| t.outputs.swap(0, 1)));
}

// ---------------------------------------------------------------------------------------------
// Acceptance of changes the commitment does not cover. The preimage contains no outpoints,
// UTXO asset/value/script, annexes or genesis hash.
// ---------------------------------------------------------------------------------------------

#[test]
fn accepts_changed_outpoints_utxo_values_and_annex() {
    let base = multi();
    let source = committed_to(&base);
    let variants = [
        with(&base, |t| t.inputs[0].txid = [0x77; 32]),
        with(&base, |t| t.inputs[0].vout = 9),
        with(&base, |t| t.inputs[0].amount = 1),
        with(&base, |t| t.inputs[0].asset = [5; 32]),
        with(&base, |t| t.inputs[0].script = vec![0x52]),
        with(&base, |t| t.inputs[0].annex = Some(vec![1, 2, 3])),
        with(&base, |t| t.inputs[1].amount = 9_999),
    ];
    for tx in variants {
        Spend::new(&source).tx(tx).accepts();
    }
}

#[test]
fn accepts_changed_genesis_and_internal_key() {
    let base = multi();
    let source = committed_to(&base);
    Spend::new(&source)
        .tx(with(&base, |t| t.genesis = [9; 32]))
        .accepts();
    Spend::new(&source)
        .tx(with(&base, |t| {
            t.internal_key = "f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9"
        }))
        .accepts();
}
