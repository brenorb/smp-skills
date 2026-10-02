mod common;

use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
const PARAMETERS: [(&str, &str); 2] = [("SENDER", "@PK1"), ("RECIPIENT", "@PK2")];

#[test]
fn both_parties_can_authorize_immediately() {
    let witness = [("PATH", "Left((@SIG1, @SIG2))")];
    assert!(evaluate(SOURCE, &PARAMETERS, &witness, Tx::default()).is_ok());
}

#[test]
fn cooperative_path_also_remains_usable_at_the_boundary() {
    let witness = [("PATH", "Left((@SIG1, @SIG2))")];
    let result = evaluate(
        SOURCE,
        &PARAMETERS,
        &witness,
        Tx { locktime: 1000, ..Tx::default() },
    );
    assert!(result.is_ok(), "the predicate cannot impose a strict expiry: {result:?}");
}

#[test]
fn sender_can_refund_at_the_height_boundary() {
    let witness = [("PATH", "Right(@SIG1)")];
    let result = evaluate(
        SOURCE,
        &PARAMETERS,
        &witness,
        Tx { locktime: 1000, ..Tx::default() },
    );
    assert!(result.is_ok(), "sender-only refund should pass at 1000: {result:?}");
}

#[test]
fn sender_can_refund_above_the_height_boundary() {
    let witness = [("PATH", "Right(@SIG1)")];
    let result = evaluate(
        SOURCE,
        &PARAMETERS,
        &witness,
        Tx { locktime: 1001, ..Tx::default() },
    );
    assert!(result.is_ok(), "sender-only refund should pass above 1000: {result:?}");
}

#[test]
fn sender_only_refund_is_rejected_below_the_height_boundary() {
    let witness = [("PATH", "Right(@SIG1)")];
    let result = evaluate(
        SOURCE,
        &PARAMETERS,
        &witness,
        Tx { locktime: 999, ..Tx::default() },
    )
    .unwrap_err();
    assert_eq!(result.stage, "execution", "unexpected fixture/type failure: {result:?}");
}

#[test]
fn invalid_sender_signature_rejects_the_refund() {
    let witness = [("PATH", "Right(@INVALID)")];
    let result = evaluate(
        SOURCE,
        &PARAMETERS,
        &witness,
        Tx { locktime: 1000, ..Tx::default() },
    )
    .unwrap_err();
    assert_eq!(result.stage, "execution", "unexpected fixture/type failure: {result:?}");
}

#[test]
fn invalid_signature_from_either_party_rejects_cooperative_spend() {
    for witness in [
        "Left((@INVALID, @SIG2))",
        "Left((@SIG1, @INVALID))",
    ] {
        let result = evaluate(SOURCE, &PARAMETERS, &[("PATH", witness)], Tx::default())
            .unwrap_err();
        assert_eq!(result.stage, "execution", "unexpected fixture/type failure: {result:?}");
    }
}
