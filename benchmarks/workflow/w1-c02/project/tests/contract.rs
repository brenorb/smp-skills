mod common;

use common::{evaluate, Tx};
use simplex::simplicityhl::elements::hashes::{sha256, Hash};
use simplex::simplicityhl::simplicity::bitcoin::secp256k1;

const SOURCE: &str = include_str!("../simf/contract.simf");
const REQUESTED_HASH: &str = "132f39a98c31baaddba6525f5d43f2954472097fa15265f45130bfdb70e51def";

fn test_key_hash(secret_byte: u8) -> String {
    let secp = secp256k1::Secp256k1::new();
    let mut bytes = [0; 32];
    bytes[31] = secret_byte;
    let secret = secp256k1::SecretKey::from_slice(&bytes).unwrap();
    let keypair = secp256k1::Keypair::from_secret_key(&secp, &secret);
    let public_key = keypair.x_only_public_key().0.serialize();
    format!("0x{}", sha256::Hash::hash(&public_key))
}

fn arguments(hash: &str) -> [(&'static str, &str); 1] {
    [("EXPECTED_PUBLIC_KEY_HASH", hash)]
}

fn witnesses<'a>(key: &'a str, signature: &'a str) -> [(&'static str, &'a str); 2] {
    [("PUBLIC_KEY", key), ("SIGNATURE", signature)]
}

#[test]
fn matching_key_hash_and_valid_full_transaction_signature_are_accepted() {
    assert_eq!(test_key_hash(1), format!("0x{REQUESTED_HASH}"));
    assert!(evaluate(
        SOURCE,
        &arguments(&format!("0x{REQUESTED_HASH}")),
        &witnesses("@PK1", "@SIG1"),
        Tx::default(),
    )
    .is_ok());
}

#[test]
fn requested_hash_rejects_an_unrelated_revealed_key() {
    let error = evaluate(
        SOURCE,
        &arguments(&format!("0x{REQUESTED_HASH}")),
        &witnesses("@PK2", "@SIG2"),
        Tx::default(),
    )
    .unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn wrong_revealed_key_is_rejected_even_with_another_keys_valid_signature() {
    let expected = test_key_hash(1);
    let error = evaluate(
        SOURCE,
        &arguments(&expected),
        &witnesses("@PK2", "@SIG2"),
        Tx::default(),
    )
    .unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn invalid_signature_is_rejected_after_key_hash_matches() {
    let expected = test_key_hash(1);
    let error = evaluate(
        SOURCE,
        &arguments(&expected),
        &witnesses("@PK1", "@INVALID"),
        Tx::default(),
    )
    .unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn signature_over_pre_mutation_transaction_is_rejected() {
    let expected = test_key_hash(1);
    let error = evaluate(
        SOURCE,
        &arguments(&expected),
        &witnesses("@PK1", "@SIG1"),
        Tx {
            mutate_output_after_signing: true,
            ..Tx::default()
        },
    )
    .unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}
