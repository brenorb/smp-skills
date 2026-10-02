mod common;

use common::{evaluate, pubkey_hash, Tx};

const REQUESTED_HASH: &str = "0x132f39a98c31baaddba6525f5d43f2954472097fa15265f45130bfdb70e51def";
const SOURCE: &str = include_str!("../simf/p2pk.simf");

fn spend(expected_hash: &str, public_key: usize, signature: &str, tx: Tx) -> Result<(), common::Failure> {
    let key_witness = format!("@PK{public_key}");
    evaluate(
        SOURCE,
        &[("EXPECTED_PUBLIC_KEY_HASH", expected_hash)],
        &[("PUBLIC_KEY", key_witness.as_str()), ("SIGNATURE", signature)],
        tx,
    )
}

#[test]
fn matching_fixture_key_and_its_transaction_signature_are_accepted() {
    let key_hash = pubkey_hash(1);
    assert_eq!(spend(&key_hash, 1, "@SIG1", Tx::default()).unwrap(), ());
}

#[test]
fn supplied_hash_matches_fixture_key_one_and_authorizes_its_signature() {
    let matches: Vec<usize> = (1..=8)
        .filter(|index| pubkey_hash(*index) == REQUESTED_HASH)
        .collect();
    println!("fixture keys matching requested hash: {matches:?}");
    assert_eq!(matches, vec![1], "fixture key hash must be established, not assumed");
    assert!(spend(REQUESTED_HASH, 1, "@SIG1", Tx::default()).is_ok());
}

#[test]
fn a_different_public_key_hash_is_rejected() {
    let other_hash = pubkey_hash(2);
    assert_ne!(other_hash, pubkey_hash(1), "negative hash must differ from revealed key hash");
    let error = spend(&other_hash, 1, "@SIG1", Tx::default()).unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected fixture/type failure: {error:?}");
}

#[test]
fn signature_from_another_key_is_rejected_even_when_hash_matches() {
    let error = spend(&pubkey_hash(1), 1, "@SIG2", Tx::default()).unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected fixture/type failure: {error:?}");
}

#[test]
fn signature_does_not_authorize_a_transaction_changed_after_signing() {
    let error = spend(
        &pubkey_hash(1),
        1,
        "@SIG1",
        Tx { mutate_output_after_signing: true, ..Tx::default() },
    )
    .unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected fixture/type failure: {error:?}");
}
