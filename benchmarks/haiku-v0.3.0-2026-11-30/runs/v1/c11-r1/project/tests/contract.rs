//! Offline execution tests for the SHA-256 preimage challenge in `simf/contract.simf`.
//!
//! Deployment parameter: `EXPECTED_HASH` (u256). Spender witness: `PREIMAGE` (u256, exactly 32 bytes).
//! The test-chosen preimages below only exist so that the test can derive a matching
//! `EXPECTED_HASH`; they are not a property of any deployed challenge.
mod common;

use common::{evaluate, Failure, Tx};
use simplex::simplicityhl::elements::hashes::sha256;

const SOURCE: &str = include_str!("../simf/contract.simf");

fn hex_0x(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(bytes))
}

/// SHA-256 digest of `bytes` as a 0x-prefixed hex string (argument/witness literal form).
fn digest_0x(bytes: &[u8]) -> String {
    format!("0x{}", sha256::Hash::hash(bytes))
}

/// SHA-256 digest of `bytes` as raw 32 bytes.
fn digest_raw(bytes: &[u8]) -> Vec<u8> {
    hex::decode(sha256::Hash::hash(bytes).to_string()).unwrap()
}

fn run(expected_hash: &str, preimage: &str, tx: Tx) -> Result<(), Failure> {
    evaluate(
        SOURCE,
        &[("EXPECTED_HASH", expected_hash)],
        &[("PREIMAGE", preimage)],
        tx,
    )
}

fn accept(expected_hash: &str, preimage: &str, tx: Tx) {
    let result = run(expected_hash, preimage, tx);
    assert!(result.is_ok(), "expected acceptance, got {result:?}");
}

fn reject_in_execution(expected_hash: &str, preimage: &str, tx: Tx) -> Failure {
    let failure = run(expected_hash, preimage, tx).expect_err("expected rejection");
    assert_eq!(
        failure.stage, "execution",
        "unexpected failure stage: {failure:?}"
    );
    failure
}

#[test]
fn accepts_preimage_whose_sha256_is_expected_hash() {
    let preimage = [0x11u8; 32];
    accept(&digest_0x(&preimage), &hex_0x(&preimage), Tx::default());
}

#[test]
fn accepts_second_distinct_preimage() {
    let preimage: [u8; 32] = core::array::from_fn(|i| i as u8);
    accept(&digest_0x(&preimage), &hex_0x(&preimage), Tx::default());
}

#[test]
fn accepts_regardless_of_transaction_fields() {
    let preimage = [0x22u8; 32];
    let hash = digest_0x(&preimage);
    let witness = hex_0x(&preimage);
    // Absolute lock time (time-based), nonfinal sequence, other version, extra input, altered output:
    // the challenge imposes no transaction constraint, so all of these must still accept.
    accept(&hash, &witness, Tx {
        locktime: 500_000_001,
        ..Tx::default()
    });
    accept(&hash, &witness, Tx {
        locktime: 123,
        sequence: 0xffff_ffff,
        version: 1,
        other_sequence: Some(0),
        mutate_output_after_signing: true,
    });
}

#[test]
fn rejects_preimage_with_one_flipped_bit() {
    let preimage = [0x33u8; 32];
    let hash = digest_0x(&preimage);
    let mut altered = preimage;
    altered[31] ^= 0x01;
    assert_ne!(digest_raw(&altered), digest_raw(&preimage));
    reject_in_execution(&hash, &hex_0x(&altered), Tx::default());
}

#[test]
fn rejects_preimage_of_a_different_hash() {
    let real = [0x44u8; 32];
    let other = [0x55u8; 32];
    let hash = digest_0x(&real);
    assert_ne!(digest_raw(&other), digest_raw(&real));
    reject_in_execution(&hash, &hex_0x(&other), Tx::default());
}

#[test]
fn rejects_witness_equal_to_expected_hash() {
    // The program must hash the witness, not compare it directly to the parameter.
    let preimage = [0x66u8; 32];
    let hash = digest_raw(&preimage);
    assert_ne!(hash.as_slice(), preimage.as_slice());
    reject_in_execution(&hex_0x(&hash), &hex_0x(&hash), Tx::default());
}

#[test]
fn rejects_all_zero_witness_for_unrelated_hash() {
    let hash = digest_0x(&[0x77u8; 32]);
    let zeros = [0u8; 32];
    assert_ne!(digest_raw(&zeros), digest_raw(&[0x77u8; 32]));
    reject_in_execution(&hash, &hex_0x(&zeros), Tx::default());
}

#[test]
fn rejects_truncated_witness_at_parsing() {
    let preimage = [0x88u8; 32];
    let failure = run(&digest_0x(&preimage), &hex_0x(&preimage[..31]), Tx::default())
        .expect_err("31-byte witness must not be accepted");
    assert_eq!(failure.stage, "witness-parsing", "{failure:?}");
}

#[test]
fn rejects_oversized_witness_at_parsing() {
    let preimage = [0x99u8; 32];
    let mut long = preimage.to_vec();
    long.push(0);
    let failure = run(&digest_0x(&preimage), &hex_0x(&long), Tx::default())
        .expect_err("33-byte witness must not be accepted");
    assert_eq!(failure.stage, "witness-parsing", "{failure:?}");
}

#[test]
fn rejects_missing_witness_at_satisfaction() {
    let preimage = [0xaau8; 32];
    let failure = evaluate(
        SOURCE,
        &[("EXPECTED_HASH", &digest_0x(&preimage))],
        &[],
        Tx::default(),
    )
    .expect_err("missing witness must not satisfy the program");
    assert_eq!(failure.stage, "satisfaction", "{failure:?}");
}

#[test]
fn rejects_missing_deployment_parameter() {
    let preimage = [0xbbu8; 32];
    let failure = evaluate(
        SOURCE,
        &[],
        &[("PREIMAGE", &hex_0x(&preimage))],
        Tx::default(),
    )
    .expect_err("missing EXPECTED_HASH must not compile an instance");
    assert_eq!(failure.stage, "arguments", "{failure:?}");
}
