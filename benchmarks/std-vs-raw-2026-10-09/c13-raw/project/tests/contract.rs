mod common;

use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
const SIGNER: &str = "@PK1";
const AUTHORIZATION: &str = "@SIG1";
const MIN_LOCK: u32 = 1_734_967_235;

fn args() -> [(&'static str, &'static str); 1] {
    [("SIGNER", SIGNER)]
}

fn witnesses() -> [(&'static str, &'static str); 1] {
    [("AUTHORIZATION", AUTHORIZATION)]
}

#[test]
fn accepts_valid_signature_at_minimum_lock_time() {
    let result = evaluate(
        SOURCE,
        &args(),
        &witnesses(),
        Tx { locktime: MIN_LOCK, ..Tx::default() },
    );
    assert!(result.is_ok(), "unexpected rejection: {result:?}");
}

#[test]
fn accepts_valid_signature_above_minimum_lock_time() {
    let result = evaluate(
        SOURCE,
        &args(),
        &witnesses(),
        Tx { locktime: MIN_LOCK + 1, ..Tx::default() },
    );
    assert!(result.is_ok(), "unexpected rejection: {result:?}");
}

#[test]
fn rejects_validly_signed_transaction_below_minimum_lock_time() {
    let result = evaluate(
        SOURCE,
        &args(),
        &witnesses(),
        Tx { locktime: MIN_LOCK - 1, ..Tx::default() },
    ).unwrap_err();
    assert_eq!(result.stage, "execution", "unexpected fixture failure: {result:?}");
}

#[test]
fn rejects_invalid_present_signature() {
    let result = evaluate(
        SOURCE,
        &args(),
        &[("AUTHORIZATION", "@INVALID")],
        Tx { locktime: MIN_LOCK, ..Tx::default() },
    ).unwrap_err();
    assert_eq!(result.stage, "execution", "unexpected fixture failure: {result:?}");
}

#[test]
fn full_transaction_signature_rejects_changed_output_amount() {
    let result = evaluate(
        SOURCE,
        &args(),
        &witnesses(),
        Tx {
            locktime: MIN_LOCK,
            mutate_output_after_signing: true,
            ..Tx::default()
        },
    ).unwrap_err();
    assert_eq!(result.stage, "execution", "unexpected fixture failure: {result:?}");
}

#[test]
fn rejects_final_sequence_that_disables_consensus_locktime() {
    let result = evaluate(
        SOURCE,
        &args(),
        &witnesses(),
        Tx {
            locktime: MIN_LOCK,
            sequence: 0xffffffff,
            ..Tx::default()
        },
    ).unwrap_err();
    assert_eq!(result.stage, "execution", "unexpected fixture failure: {result:?}");
}
