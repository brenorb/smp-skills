mod common;
use common::{evaluate, pubkey_hash, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// The deployment parameter: SHA256 of the expected 32-byte x-only public key.
const EXPECTED_PK_HASH: &str = "0x132f39a98c31baaddba6525f5d43f2954472097fa15265f45130bfdb70e51def";

/// Fixture key @PK1 is derived from secret 1; its x-only hash equals the
/// requested literal (verified in the test below), so it is the only fixture
/// key that satisfies the stored hash.
fn params() -> [(&str, &str); 1] {
    [("EXPECTED_PUBLIC_KEY_HASH", EXPECTED_PK_HASH)]
}

fn sig_witness(key: &str, sig: &str) -> [(&str, &str); 2] {
    [("PUBLIC_KEY", key), ("SIGNATURE", sig)]
}

#[test]
fn premise_fixture_key1_hashes_to_requested_literal() {
    // Establish the fixture/parameter correspondence before classifying any
    // case positive or negative.
    assert_eq!(pubkey_hash(1), EXPECTED_PK_HASH);
}

#[test]
fn accepts_revealed_key_with_matching_hash_and_valid_signature() {
    assert_eq!(pubkey_hash(1), EXPECTED_PK_HASH);
    let result = evaluate(SOURCE, &params(), &sig_witness("@PK1", "@SIG1"), Tx::default());
    assert!(
        result.is_ok(),
        "expected spend to be authorized, got {:?}",
        result.err()
    );
}

#[test]
fn rejects_key_whose_hash_differs_from_stored_value() {
    // @PK2 is revealed with a valid signature over the transaction digest;
    // the spend must fail on the hash gate alone.
    assert_ne!(pubkey_hash(2), EXPECTED_PK_HASH);
    let error = evaluate(SOURCE, &params(), &sig_witness("@PK2", "@SIG2"), Tx::default())
        .expect_err("a key not hashing to the stored value must not spend");
    assert_eq!(
        error.stage, "execution",
        "rejection must come from the spent predicate, not test plumbing: {error:?}"
    );
}

#[test]
fn rejects_invalid_signature_from_hash_matching_key() {
    // @PK1 satisfies the hash gate, but the zeroed signature cannot verify.
    assert_eq!(pubkey_hash(1), EXPECTED_PK_HASH);
    let error = evaluate(SOURCE, &params(), &sig_witness("@PK1", "@INVALID"), Tx::default())
        .expect_err("a zeroed signature must not verify");
    assert_eq!(
        error.stage, "execution",
        "rejection must come from signature verification, not test plumbing: {error:?}"
    );
}

#[test]
fn rejects_signature_when_transaction_changes_after_signing() {
    // @SIG1 is valid over the original digest; mutating an output after
    // signing changes the complete transaction digest, so it must fail.
    assert_eq!(pubkey_hash(1), EXPECTED_PK_HASH);
    let tx = Tx { mutate_output_after_signing: true, ..Tx::default() };
    let error = evaluate(SOURCE, &params(), &sig_witness("@PK1", "@SIG1"), tx)
        .expect_err("a signature over a different transaction must not verify");
    assert_eq!(
        error.stage, "execution",
        "rejection must come from signature verification, not test plumbing: {error:?}"
    );
}
