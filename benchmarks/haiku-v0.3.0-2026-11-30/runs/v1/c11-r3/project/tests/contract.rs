mod common;
use common::{evaluate, pubkey_hash, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

const ZERO32: &str = "0x0000000000000000000000000000000000000000000000000000000000000000";

// Fixture key 1 is a real 32-byte preimage; its SHA-256 is the target.
// Fixture key 2 is a different 32-byte value with a different SHA-256.
#[test]
fn fixture_hashes_are_distinct() {
    assert_ne!(pubkey_hash(1), pubkey_hash(2));
    assert_ne!(pubkey_hash(1), ZERO32);
}

#[test]
fn accepts_correct_preimage() {
    let target = pubkey_hash(1);
    let result = evaluate(
        SOURCE,
        &[("TARGET_HASH", target.as_str())],
        &[("PREIMAGE", "@PK1")],
        Tx::default(),
    );
    assert!(result.is_ok(), "expected acceptance: {result:?}");
}

#[test]
fn accepts_correct_preimage_regardless_of_transaction_fields() {
    let target = pubkey_hash(1);
    let args = [("TARGET_HASH", target.as_str())];
    let wit = [("PREIMAGE", "@PK1")];
    let variants = [
        Tx { locktime: 500_000_001, ..Tx::default() },
        Tx { locktime: 123, sequence: 0xffff_ffff, ..Tx::default() },
        Tx { version: 1, ..Tx::default() },
        Tx { other_sequence: Some(0xffff_ffff), ..Tx::default() },
        Tx { mutate_output_after_signing: true, ..Tx::default() },
    ];
    for tx in variants {
        let result = evaluate(SOURCE, &args, &wit, tx);
        assert!(result.is_ok(), "expected acceptance for {tx:?}: {result:?}");
    }
}

#[test]
fn rejects_wrong_preimage_of_32_bytes() {
    let target = pubkey_hash(1);
    let err = evaluate(
        SOURCE,
        &[("TARGET_HASH", target.as_str())],
        &[("PREIMAGE", "@PK2")],
        Tx::default(),
    )
    .unwrap_err();
    assert_eq!(err.stage, "execution", "unexpected failure: {err:?}");
}

#[test]
fn rejects_all_zero_preimage() {
    let target = pubkey_hash(1);
    let err = evaluate(
        SOURCE,
        &[("TARGET_HASH", target.as_str())],
        &[("PREIMAGE", ZERO32)],
        Tx::default(),
    )
    .unwrap_err();
    assert_eq!(err.stage, "execution", "unexpected failure: {err:?}");
}

#[test]
fn rejects_correct_preimage_against_different_target() {
    let target = pubkey_hash(2);
    assert_ne!(target, pubkey_hash(1), "target must differ from key 1 hash");
    let err = evaluate(
        SOURCE,
        &[("TARGET_HASH", target.as_str())],
        &[("PREIMAGE", "@PK1")],
        Tx::default(),
    )
    .unwrap_err();
    assert_eq!(err.stage, "execution", "unexpected failure: {err:?}");
}

#[test]
fn rejects_missing_witness() {
    let target = pubkey_hash(1);
    let err = evaluate(SOURCE, &[("TARGET_HASH", target.as_str())], &[], Tx::default())
        .unwrap_err();
    assert_eq!(err.stage, "satisfaction", "unexpected failure: {err:?}");
}

#[test]
fn rejects_malformed_short_preimage() {
    let target = pubkey_hash(1);
    let short = "0x0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
    let err = evaluate(
        SOURCE,
        &[("TARGET_HASH", target.as_str())],
        &[("PREIMAGE", short)],
        Tx::default(),
    )
    .unwrap_err();
    assert_eq!(err.stage, "witness-parsing", "unexpected failure: {err:?}");
}
