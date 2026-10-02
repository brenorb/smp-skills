mod common;

use common::{evaluate, pubkey_hash, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

#[test]
fn matching_hash_and_transaction_signature_are_accepted() {
    let result = evaluate(
        SOURCE,
        &[("EXPECTED_PUBKEY_HASH", "0x132f39a98c31baaddba6525f5d43f2954472097fa15265f45130bfdb70e51def")],
        &[("PUBLIC_KEY", "@PK1"), ("SIGNATURE", "@SIG1")],
        Tx::default(),
    );
    assert!(result.is_ok(), "unexpected failure: {result:?}");
}

#[test]
fn different_expected_hash_is_rejected() {
    let different_hash = pubkey_hash(2);
    let result = evaluate(
        SOURCE,
        &[("EXPECTED_PUBKEY_HASH", &different_hash)],
        &[("PUBLIC_KEY", "@PK1"), ("SIGNATURE", "@SIG1")],
        Tx::default(),
    );
    let error = result.unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn revealed_key_must_match_expected_hash() {
    let expected_hash = pubkey_hash(1);
    let result = evaluate(
        SOURCE,
        &[("EXPECTED_PUBKEY_HASH", &expected_hash)],
        &[("PUBLIC_KEY", "@PK2"), ("SIGNATURE", "@SIG2")],
        Tx::default(),
    );
    let error = result.unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn invalid_signature_is_rejected_when_hash_matches() {
    let expected_hash = pubkey_hash(1);
    let result = evaluate(
        SOURCE,
        &[("EXPECTED_PUBKEY_HASH", &expected_hash)],
        &[("PUBLIC_KEY", "@PK1"), ("SIGNATURE", "@INVALID")],
        Tx::default(),
    );
    let error = result.unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn signature_covers_the_complete_transaction_digest() {
    let expected_hash = pubkey_hash(1);
    let result = evaluate(
        SOURCE,
        &[("EXPECTED_PUBKEY_HASH", &expected_hash)],
        &[("PUBLIC_KEY", "@PK1"), ("SIGNATURE", "@SIG1")],
        Tx {
            mutate_output_after_signing: true,
            ..Tx::default()
        },
    );
    let error = result.unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}
