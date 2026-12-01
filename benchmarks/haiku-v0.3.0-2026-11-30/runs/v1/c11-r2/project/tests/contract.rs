mod common;
use common::{evaluate, Failure, Tx};
use simplex::simplicityhl::elements::hashes::sha256;

const SOURCE: &str = include_str!("../simf/contract.simf");

const X: [u8; 32] = [0x5a; 32];
const Y: [u8; 32] = [0x5b; 32];
const ZERO: [u8; 32] = [0u8; 32];

/// Raw 32-byte value as the 0x-prefixed u256 literal used by the evaluator.
fn hex32(bytes: [u8; 32]) -> String {
    format!("0x{}", hex::encode(bytes))
}

/// SHA-256 of the raw 32 bytes, as a 0x-prefixed u256 literal (native byte order).
fn sha(bytes: [u8; 32]) -> String {
    format!("0x{}", sha256::Hash::hash(&bytes))
}

fn run(target: &str, witness: &str, tx: Tx) -> Result<(), Failure> {
    evaluate(SOURCE, &[("TARGET_HASH", target)], &[("PREIMAGE", witness)], tx)
}

fn assert_execution_rejects(result: Result<(), Failure>) {
    let error = result.expect_err("spend should be rejected");
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn accepts_preimage_matching_target() {
    let target = sha(X);
    assert_ne!(target, hex32(X), "target must not equal the preimage itself");
    assert!(run(&target, &hex32(X), Tx::default()).is_ok());
}

#[test]
fn hash_primitive_matches_known_answer() {
    // SHA-256 of 32 zero bytes (known-answer check independent of the contract).
    let expected = "0x66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925";
    assert_eq!(sha(ZERO), expected);
    assert!(run(expected, &hex32(ZERO), Tx::default()).is_ok());
}

#[test]
fn rejects_wrong_preimage() {
    let target = sha(X);
    assert_ne!(sha(X), sha(Y));
    assert_execution_rejects(run(&target, &hex32(Y), Tx::default()));
}

#[test]
fn rejects_wrong_target() {
    let target = sha(Y);
    assert_ne!(target, sha(X));
    assert_execution_rejects(run(&target, &hex32(X), Tx::default()));
}

#[test]
fn rejects_single_bit_flip_of_preimage() {
    let mut flipped = X;
    flipped[31] ^= 0x01;
    assert_execution_rejects(run(&sha(X), &hex32(flipped), Tx::default()));
}

#[test]
fn rejects_hash_of_preimage_as_witness() {
    // Witness equal to the target (a hash of X) must not pass: the contract
    // hashes the witness once, so H(H(X)) != H(X).
    let target = sha(X);
    let mut hashed = [0u8; 32];
    hashed.copy_from_slice(&hex::decode(&target[2..]).unwrap());
    assert_execution_rejects(run(&target, &hex32(hashed), Tx::default()));
}

#[test]
fn rejects_witness_shorter_than_32_bytes() {
    let short = format!("0x{}", hex::encode([0x5a; 31]));
    let error = run(&sha(X), &short, Tx::default()).expect_err("31-byte witness must fail");
    assert_eq!(error.stage, "witness-parsing", "unexpected failure: {error:?}");
}

#[test]
fn rejects_witness_longer_than_32_bytes() {
    let long = format!("0x{}", hex::encode([0x5a; 33]));
    let error = run(&sha(X), &long, Tx::default()).expect_err("33-byte witness must fail");
    assert_eq!(error.stage, "witness-parsing", "unexpected failure: {error:?}");
}

#[test]
fn rejects_missing_witness() {
    let error = evaluate(SOURCE, &[("TARGET_HASH", &sha(X))], &[], Tx::default())
        .expect_err("missing PREIMAGE must fail");
    assert_eq!(error.stage, "satisfaction", "unexpected failure: {error:?}");
}

#[test]
fn rejects_missing_target_parameter() {
    let error = evaluate(SOURCE, &[], &[("PREIMAGE", &hex32(X))], Tx::default())
        .expect_err("missing TARGET_HASH must fail");
    assert_eq!(error.stage, "arguments", "unexpected failure: {error:?}");
}

#[test]
fn accepts_regardless_of_transaction_fields() {
    // The predicate imposes no transaction constraint: any environment passes.
    let target = sha(X);
    let variants = [
        Tx::default(),
        Tx { locktime: 500_000_000, ..Tx::default() },
        Tx { locktime: 1_000, ..Tx::default() },
        Tx { sequence: 0xffff_ffff, ..Tx::default() },
        Tx { version: 1, ..Tx::default() },
        Tx { other_sequence: Some(0xffff_ffff), ..Tx::default() },
        Tx { mutate_output_after_signing: true, ..Tx::default() },
    ];
    for tx in variants {
        assert!(run(&target, &hex32(X), tx).is_ok(), "rejected under {tx:?}");
    }
}
