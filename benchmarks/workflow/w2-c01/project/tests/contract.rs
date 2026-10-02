mod common;

use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/p2pk.simf");

fn expect_execution_rejection(result: Result<(), common::Failure>) {
    let failure = result.expect_err("contract should reject this spend");
    assert_eq!(
        failure.stage, "execution",
        "expected policy rejection, got {failure:?}"
    );
}

#[test]
fn owner_signature_over_complete_transaction_is_accepted() {
    assert!(evaluate(
        SOURCE,
        &[("OWNER", "@PK1")],
        &[("AUTHORIZATION", "@SIG1")],
        Tx::default(),
    )
    .is_ok());
}

#[test]
fn invalid_signature_is_rejected() {
    expect_execution_rejection(evaluate(
        SOURCE,
        &[("OWNER", "@PK1")],
        &[("AUTHORIZATION", "@INVALID")],
        Tx::default(),
    ));
}

#[test]
fn signature_from_another_key_is_rejected() {
    expect_execution_rejection(evaluate(
        SOURCE,
        &[("OWNER", "@PK1")],
        &[("AUTHORIZATION", "@SIG2")],
        Tx::default(),
    ));
}

#[test]
fn changing_transaction_after_signing_is_rejected() {
    expect_execution_rejection(evaluate(
        SOURCE,
        &[("OWNER", "@PK1")],
        &[("AUTHORIZATION", "@SIG1")],
        Tx {
            mutate_output_after_signing: true,
            ..Tx::default()
        },
    ));
}
