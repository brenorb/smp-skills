//! Offline execution tests for the SHA-256 preimage challenge.
//! Accept iff SHA256(raw 32 bytes of PREIMAGE) == TARGET; no tx constraints.
mod common;
use common::{evaluate, Failure, Tx};
use simplex::simplicityhl::elements::hashes::{sha256, Hash};

const SOURCE: &str = include_str!("../simf/contract.simf");
const ZERO: [u8; 32] = [0u8; 32];

fn hex32(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(bytes))
}

/// SHA-256 computed by the library, independent of the contract's jets.
fn digest(bytes: &[u8; 32]) -> [u8; 32] {
    sha256::Hash::hash(bytes).to_byte_array()
}

fn run(target: &[u8; 32], preimage: &[u8; 32], tx: Tx) -> Result<(), Failure> {
    evaluate(
        SOURCE,
        &[("TARGET", &hex32(target))],
        &[("PREIMAGE", &hex32(preimage))],
        tx,
    )
}

fn sequence_pattern() -> [u8; 32] {
    let mut p = [0u8; 32];
    for (i, b) in p.iter_mut().enumerate() {
        *b = i as u8;
    }
    p
}

#[test]
fn known_vector_sha256_of_zero_block() {
    assert_eq!(
        hex::encode(digest(&ZERO)),
        "66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925"
    );
}

#[test]
fn accepts_zero_block_preimage() {
    let target = digest(&ZERO);
    assert!(run(&target, &ZERO, Tx::default()).is_ok());
}

#[test]
fn accepts_all_ones_preimage() {
    let p = [0x01u8; 32];
    let target = digest(&p);
    assert!(run(&target, &p, Tx::default()).is_ok());
}

#[test]
fn accepts_sequence_pattern_preimage() {
    let p = sequence_pattern();
    let target = digest(&p);
    assert!(run(&target, &p, Tx::default()).is_ok());
}

#[test]
fn accepts_regardless_of_transaction_fields() {
    let p = sequence_pattern();
    let target = digest(&p);
    let variants = [
        Tx::default(),
        Tx { locktime: 500_000_001, ..Tx::default() },
        Tx { locktime: 100, ..Tx::default() },
        Tx { version: 1, ..Tx::default() },
        Tx { sequence: 0xffff_ffff, ..Tx::default() },
        Tx { other_sequence: Some(0), ..Tx::default() },
        Tx { mutate_output_after_signing: true, ..Tx::default() },
    ];
    for tx in variants {
        assert!(run(&target, &p, tx).is_ok(), "tx {tx:?} should be accepted");
    }
}

#[test]
fn rejects_wrong_preimage() {
    let target = digest(&ZERO);
    let wrong = [0x01u8; 32];
    assert_ne!(digest(&wrong), target, "fixture sanity: hashes must differ");
    let err = run(&target, &wrong, Tx::default()).unwrap_err();
    assert_eq!(err.stage, "execution", "{err:?}");
}

#[test]
fn rejects_single_bit_flip_of_preimage() {
    let p = sequence_pattern();
    let target = digest(&p);
    let mut flipped = p;
    flipped[31] ^= 1;
    assert_ne!(digest(&flipped), target);
    let err = run(&target, &flipped, Tx::default()).unwrap_err();
    assert_eq!(err.stage, "execution", "{err:?}");
}

#[test]
fn rejects_byte_reversed_preimage() {
    let p = sequence_pattern();
    let target = digest(&p);
    let mut reversed = p;
    reversed.reverse();
    assert_ne!(digest(&reversed), target);
    let err = run(&target, &reversed, Tx::default()).unwrap_err();
    assert_eq!(err.stage, "execution", "{err:?}");
}

#[test]
fn rejects_preimage_equal_to_target() {
    // Hashing the digest again does not give the digest back.
    let target = digest(&ZERO);
    assert_ne!(digest(&target), target);
    let err = run(&target, &target, Tx::default()).unwrap_err();
    assert_eq!(err.stage, "execution", "{err:?}");
}

#[test]
fn rejects_preimage_when_transaction_is_altered() {
    let target = digest(&ZERO);
    let wrong = [0x02u8; 32];
    let err = run(&target, &wrong, Tx { mutate_output_after_signing: true, ..Tx::default() })
        .unwrap_err();
    assert_eq!(err.stage, "execution", "{err:?}");
}

#[test]
fn rejects_witness_shorter_than_32_bytes() {
    let target = digest(&ZERO);
    let short = format!("0x{}", "00".repeat(31));
    let err = evaluate(
        SOURCE,
        &[("TARGET", &hex32(&target))],
        &[("PREIMAGE", &short)],
        Tx::default(),
    )
    .unwrap_err();
    assert_eq!(err.stage, "witness-parsing", "{err:?}");
}

#[test]
fn rejects_witness_longer_than_32_bytes() {
    let target = digest(&ZERO);
    let long = format!("0x{}", "00".repeat(33));
    let err = evaluate(
        SOURCE,
        &[("TARGET", &hex32(&target))],
        &[("PREIMAGE", &long)],
        Tx::default(),
    )
    .unwrap_err();
    assert_eq!(err.stage, "witness-parsing", "{err:?}");
}

#[test]
fn rejects_missing_witness() {
    let target = digest(&ZERO);
    let err = evaluate(SOURCE, &[("TARGET", &hex32(&target))], &[], Tx::default()).unwrap_err();
    assert_eq!(err.stage, "satisfaction", "{err:?}");
}

#[test]
fn rejects_missing_target_parameter() {
    let err = evaluate(SOURCE, &[], &[("PREIMAGE", &hex32(&ZERO))], Tx::default()).unwrap_err();
    assert_eq!(err.stage, "arguments", "{err:?}");
}
