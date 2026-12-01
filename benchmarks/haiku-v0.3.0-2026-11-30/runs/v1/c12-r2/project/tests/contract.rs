mod common;
use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
const TARGET: &str = "0xae3d019b30529c6044d2b3d7ee2e0ee5db51a7f05ed5db8f089cd5d455f1fc5d";

// A rejection must come from execution: compilation, argument or satisfaction failures would
// mean the program was never evaluated, so they do not count as evidence of rejection.
fn assert_execution_rejects(tx: Tx) {
    let err = evaluate(SOURCE, &[], &[], tx).expect_err("transaction unexpectedly accepted");
    assert_eq!(err.stage, "execution", "unexpected failure: {err:?}");
}

#[test]
fn source_has_exact_target_literal() {
    assert!(SOURCE.contains(TARGET));
}

#[test]
fn baseline_fixture_transaction_is_rejected_by_literal_target() {
    // Fixture environment: version 2, locktime 0, one non-final input with empty scriptSig,
    // one explicit output, current index 0. Its digest is not the literal target.
    assert_execution_rejects(Tx::default());
}

#[test]
fn version_change_is_rejected() {
    assert_execution_rejects(Tx { version: 1, ..Tx::default() });
    assert_execution_rejects(Tx { version: 3, ..Tx::default() });
}

#[test]
fn lock_time_change_is_rejected() {
    assert_execution_rejects(Tx { locktime: 1, ..Tx::default() });
    assert_execution_rejects(Tx { locktime: 500_000, ..Tx::default() });
}

#[test]
fn sequence_change_is_rejected() {
    assert_execution_rejects(Tx { sequence: 0xffff_ffff, ..Tx::default() });
    assert_execution_rejects(Tx { sequence: 0, ..Tx::default() });
}

#[test]
fn input_count_change_is_rejected() {
    // Adds a second input: changes num_inputs and input_sequences_hash.
    assert_execution_rejects(Tx { other_sequence: Some(0xfffffffe), ..Tx::default() });
}

#[test]
fn output_change_is_rejected() {
    // Output value differs from the one the environment was built with: changes outputs_hash.
    assert_execution_rejects(Tx { mutate_output_after_signing: true, ..Tx::default() });
}
