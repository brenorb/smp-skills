mod common;

use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

fn spend(public_key: &str, signature: &str, tx: Tx) -> Result<(), common::Failure> {
    evaluate(
        SOURCE,
        &[("PUBLIC_KEY", public_key)],
        &[("SIGNATURE", signature)],
        tx,
    )
}

#[test]
fn accepts_valid_signature_from_parameterized_key() {
    assert!(spend("@PK1", "@SIG1", Tx::default()).is_ok());
}

#[test]
fn rejects_signature_from_different_key() {
    let error = spend("@PK2", "@SIG1", Tx::default()).unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn rejects_invalid_signature() {
    let error = spend("@PK1", "@INVALID", Tx::default()).unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn rejects_signature_after_transaction_data_changes() {
    let error = spend(
        "@PK1",
        "@SIG1",
        Tx {
            mutate_output_after_signing: true,
            ..Tx::default()
        },
    )
    .unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}
