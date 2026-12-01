//! Offline execution tests for `simf/contract.simf`.
//!
//! Policy: accept iff FIRST != SECOND (as 32-byte strings) and
//! SHA256(FIRST) == SHA256(SECOND). No signature or transaction constraint.
//!
//! No accepting witness pair is known, so no test here asserts acceptance of
//! the policy. Acceptance is only exercised structurally through the
//! SHA-256 helper probe below.

mod common;
use common::{Tx, evaluate};
use simplex::simplicityhl::elements::hashes::sha256;

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Same SHA-256 helper as the contract, applied to a probe that checks its output
/// against a reference digest supplied as a witness. Used only to validate the helper.
const HASH_PROBE: &str = r#"
fn sha256_32(bytes: u256) -> u256 {
    let ctx: Ctx8 = jet::sha_256_ctx_8_init();
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_32(ctx, bytes);
    jet::sha_256_ctx_8_finalize(ctx)
}

fn main() {
    let message: u256 = witness::MESSAGE;
    let expected: u256 = witness::EXPECTED;
    assert!(jet::eq_256(sha256_32(message), expected));
}
"#;

fn hex_value(bytes: [u8; 32]) -> String {
    format!("0x{}", hex::encode(bytes))
}

fn value(n: u8) -> [u8; 32] {
    let mut bytes = [0u8; 32];
    bytes[31] = n;
    bytes
}

fn digest(bytes: [u8; 32]) -> [u8; 32] {
    sha256::Hash::hash(&bytes).to_byte_array()
}

fn run(first: &str, second: &str) -> Result<(), common::Failure> {
    evaluate(
        SOURCE,
        &[],
        &[("FIRST", first), ("SECOND", second)],
        Tx::default(),
    )
}

// ---- Rejections of the contract ----

#[test]
fn rejects_distinct_values_with_different_digests() {
    let (a, b) = (value(1), value(2));
    assert_ne!(a, b);
    assert_ne!(digest(a), digest(b));
    let error = run(&hex_value(a), &hex_value(b)).unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn rejects_single_bit_difference_with_different_digests() {
    let (a, b) = (value(0), value(1));
    assert_ne!(digest(a), digest(b));
    let error = run(&hex_value(a), &hex_value(b)).unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn rejects_identical_values_even_though_digests_match() {
    let a = value(1);
    assert_eq!(digest(a), digest(a));
    let error = run(&hex_value(a), &hex_value(a)).unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn rejects_identical_all_ones_values() {
    let a = [0xffu8; 32];
    let error = run(&hex_value(a), &hex_value(a)).unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn rejects_identical_zero_values() {
    let a = [0u8; 32];
    let error = run(&hex_value(a), &hex_value(a)).unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn rejects_missing_second_witness() {
    let error = evaluate(
        SOURCE,
        &[],
        &[("FIRST", &hex_value(value(1)))],
        Tx::default(),
    )
    .unwrap_err();
    assert_eq!(error.stage, "satisfaction", "unexpected failure: {error:?}");
}

#[test]
fn rejects_31_byte_witness() {
    let short = format!("0x{}", "11".repeat(31));
    let error = run(&short, &hex_value(value(2))).unwrap_err();
    assert_eq!(error.stage, "witness-parsing", "unexpected failure: {error:?}");
}

#[test]
fn rejects_33_byte_witness() {
    let long = format!("0x{}", "11".repeat(33));
    let error = run(&hex_value(value(2)), &long).unwrap_err();
    assert_eq!(error.stage, "witness-parsing", "unexpected failure: {error:?}");
}

#[test]
fn distinctness_failure_is_independent_of_transaction_fields() {
    // Identical witnesses stay rejected under varying transaction fields,
    // confirming no transaction-level condition is what decides the outcome.
    let a = hex_value(value(7));
    for tx in [
        Tx::default(),
        Tx { version: 1, ..Tx::default() },
        Tx { locktime: 500_000_000, ..Tx::default() },
        Tx { sequence: 0xffff_ffff, ..Tx::default() },
    ] {
        let error = evaluate(SOURCE, &[], &[("FIRST", &a), ("SECOND", &a)], tx).unwrap_err();
        assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
    }
}

// ---- SHA-256 helper validation (probe program, not the policy) ----

fn probe(message: [u8; 32], expected: [u8; 32]) -> Result<(), common::Failure> {
    evaluate(
        HASH_PROBE,
        &[],
        &[
            ("MESSAGE", &hex_value(message)),
            ("EXPECTED", &hex_value(expected)),
        ],
        Tx::default(),
    )
}

#[test]
fn probe_sha256_helper_matches_reference_digest() {
    for message in [[0u8; 32], value(1), [0xffu8; 32], value(2)] {
        assert!(probe(message, digest(message)).is_ok(), "digest mismatch for {message:?}");
    }
}

#[test]
fn probe_sha256_helper_rejects_wrong_digest() {
    let (message, wrong) = (value(1), digest(value(2)));
    assert_ne!(digest(message), wrong);
    let error = probe(message, wrong).unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}
