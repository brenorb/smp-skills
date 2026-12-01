mod common;
use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

fn assert_rejected(tx: Tx) {
    let error = evaluate(SOURCE, &[], &[], tx).unwrap_err();
    assert_eq!(
        error.stage, "execution",
        "expected a policy rejection during execution, got {error:?}"
    );
}

// The deployed literal is a fixed commitment. No fixture transaction is expected to
// match it, so every fixture transaction must be rejected by the assertion.
#[test]
fn default_fixture_transaction_is_rejected() {
    assert_rejected(Tx::default());
}

#[test]
fn version_is_committed() {
    assert_rejected(Tx { version: 1, ..Tx::default() });
    assert_rejected(Tx { version: 3, ..Tx::default() });
}

#[test]
fn lock_time_is_committed() {
    assert_rejected(Tx { locktime: 1, ..Tx::default() });
    assert_rejected(Tx { locktime: 500_000_001, ..Tx::default() });
}

#[test]
fn input_sequences_are_committed() {
    assert_rejected(Tx { sequence: 0xffff_ffff, ..Tx::default() });
    assert_rejected(Tx { other_sequence: Some(0xfffffffe), ..Tx::default() });
    assert_rejected(Tx { other_sequence: Some(0xffff_ffff), ..Tx::default() });
}

#[test]
fn outputs_are_committed() {
    assert_rejected(Tx { mutate_output_after_signing: true, ..Tx::default() });
}
