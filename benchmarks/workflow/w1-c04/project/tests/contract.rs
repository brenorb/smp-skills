mod common;

use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/payment.simf");
const PARAMETERS: [(&str, &str); 2] = [("SENDER", "@PK1"), ("RECIPIENT", "@PK2")];

#[test]
fn both_parties_can_authorize_before_the_timeout() {
    assert!(evaluate(
        SOURCE,
        &PARAMETERS,
        &[("AUTHORIZATION", "Left((@SIG1, @SIG2))")],
        Tx::default(),
    )
    .is_ok());
}

#[test]
fn both_parties_can_still_authorize_at_or_after_the_timeout() {
    assert!(evaluate(
        SOURCE,
        &PARAMETERS,
        &[("AUTHORIZATION", "Left((@SIG1, @SIG2))")],
        Tx {
            locktime: 1000,
            ..Tx::default()
        },
    )
    .is_ok());
}

#[test]
fn sender_can_recover_at_the_timeout_height() {
    assert!(evaluate(
        SOURCE,
        &PARAMETERS,
        &[("AUTHORIZATION", "Right(@SIG1)")],
        Tx {
            locktime: 1000,
            ..Tx::default()
        },
    )
    .is_ok());
}

#[test]
fn sender_can_recover_after_the_timeout_height() {
    assert!(evaluate(
        SOURCE,
        &PARAMETERS,
        &[("AUTHORIZATION", "Right(@SIG1)")],
        Tx {
            locktime: 1001,
            ..Tx::default()
        },
    )
    .is_ok());
}

#[test]
fn sender_alone_is_rejected_below_the_timeout() {
    let failure = evaluate(
        SOURCE,
        &PARAMETERS,
        &[("AUTHORIZATION", "Right(@SIG1)")],
        Tx {
            locktime: 999,
            ..Tx::default()
        },
    )
    .unwrap_err();
    assert_eq!(failure.stage, "execution", "{failure:?}");
}

#[test]
fn both_signatures_are_required_for_the_cooperative_branch() {
    let failure = evaluate(
        SOURCE,
        &PARAMETERS,
        &[("AUTHORIZATION", "Left((@SIG1, @SIG3))")],
        Tx::default(),
    )
    .unwrap_err();
    assert_eq!(failure.stage, "execution", "{failure:?}");
}

#[test]
fn sender_signature_is_required_for_the_refund_branch() {
    let failure = evaluate(
        SOURCE,
        &PARAMETERS,
        &[("AUTHORIZATION", "Right(@SIG2)")],
        Tx {
            locktime: 1000,
            ..Tx::default()
        },
    )
    .unwrap_err();
    assert_eq!(failure.stage, "execution", "{failure:?}");
}
