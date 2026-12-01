mod common;
use common::{evaluate, pubkey_hash, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
const ZERO32: &str = "0x0000000000000000000000000000000000000000000000000000000000000000";

// Fixture key 1's x-only bytes are the preimage; SHA256 of them is pubkey_hash(1).
// This is a test-only instance; the deployed hash is a deployment parameter.

#[test]
fn accepts_exact_preimage_of_expected_hash() {
    let expected = pubkey_hash(1);
    let result = evaluate(
        SOURCE,
        &[("EXPECTED_HASH", expected.as_str())],
        &[("PREIMAGE", "@PK1")],
        Tx::default(),
    );
    assert!(result.is_ok(), "expected acceptance: {result:?}");
}

#[test]
fn accepts_regardless_of_transaction_fields() {
    let expected = pubkey_hash(1);
    let variants = [
        Tx::default(),
        Tx { locktime: 500_000_123, ..Tx::default() },
        Tx { locktime: 800_000, sequence: 0, ..Tx::default() },
        Tx { version: 1, ..Tx::default() },
        Tx { version: 0, sequence: 0xffff_ffff, ..Tx::default() },
        Tx { other_sequence: Some(7), ..Tx::default() },
        Tx { mutate_output_after_signing: true, ..Tx::default() },
    ];
    for tx in variants {
        let result = evaluate(
            SOURCE,
            &[("EXPECTED_HASH", expected.as_str())],
            &[("PREIMAGE", "@PK1")],
            tx,
        );
        assert!(result.is_ok(), "tx {tx:?} should be accepted: {result:?}");
    }
}

#[test]
fn rejects_different_32_byte_preimage() {
    let expected = pubkey_hash(1);
    let error = evaluate(
        SOURCE,
        &[("EXPECTED_HASH", expected.as_str())],
        &[("PREIMAGE", "@PK2")],
        Tx::default(),
    )
    .unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn rejects_zero_preimage() {
    let expected = pubkey_hash(1);
    let error = evaluate(
        SOURCE,
        &[("EXPECTED_HASH", expected.as_str())],
        &[("PREIMAGE", ZERO32)],
        Tx::default(),
    )
    .unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn rejects_expected_hash_used_as_preimage() {
    // Double hashing: SHA256(expected) != expected, so this must be rejected.
    let expected = pubkey_hash(1);
    let error = evaluate(
        SOURCE,
        &[("EXPECTED_HASH", expected.as_str())],
        &[("PREIMAGE", expected.as_str())],
        Tx::default(),
    )
    .unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn rejects_preimage_of_a_different_hash() {
    // Witness is the true preimage of hash 1, but the deployment hash is hash 2.
    let expected = pubkey_hash(2);
    let other = pubkey_hash(1);
    assert_ne!(expected, other, "fixture hashes must differ");
    let error = evaluate(
        SOURCE,
        &[("EXPECTED_HASH", expected.as_str())],
        &[("PREIMAGE", "@PK1")],
        Tx::default(),
    )
    .unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn rejects_preimage_shorter_than_32_bytes() {
    let expected = pubkey_hash(1);
    let short = format!("0x{}", "00".repeat(31));
    let error = evaluate(
        SOURCE,
        &[("EXPECTED_HASH", expected.as_str())],
        &[("PREIMAGE", short.as_str())],
        Tx::default(),
    )
    .unwrap_err();
    assert_ne!(error.stage, "compilation", "unexpected failure: {error:?}");
    assert_ne!(error.stage, "execution", "length must fail before hashing: {error:?}");
}

#[test]
fn rejects_preimage_longer_than_32_bytes() {
    let expected = pubkey_hash(1);
    let long = format!("0x{}", "00".repeat(33));
    let error = evaluate(
        SOURCE,
        &[("EXPECTED_HASH", expected.as_str())],
        &[("PREIMAGE", long.as_str())],
        Tx::default(),
    )
    .unwrap_err();
    assert_ne!(error.stage, "compilation", "unexpected failure: {error:?}");
    assert_ne!(error.stage, "execution", "length must fail before hashing: {error:?}");
}

#[test]
fn rejects_short_deployment_hash() {
    let error = evaluate(
        SOURCE,
        &[("EXPECTED_HASH", "0x00")],
        &[("PREIMAGE", "@PK1")],
        Tx::default(),
    )
    .unwrap_err();
    assert_eq!(error.stage, "arguments", "unexpected failure: {error:?}");
}
