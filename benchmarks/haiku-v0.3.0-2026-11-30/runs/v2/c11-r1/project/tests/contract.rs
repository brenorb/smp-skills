//! Execution tests for the SHA-256 preimage challenge in simf/contract.simf.
//! Parameter TARGET_HASH (u256), witness PREIMAGE (u256). Accept iff SHA-256(PREIMAGE) == TARGET_HASH.
//! Expected digests are computed with the fixture's independent `sha256` helper, not by the contract.
mod common;
use common::{Input, Spend, Tx, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// SimplicityHL u256 literal: 0x followed by exactly 64 hex digits.
fn lit(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(bytes))
}

/// Target parameter that a given 32-byte preimage satisfies.
fn target_for(preimage: &[u8; 32]) -> String {
    lit(&sha256(preimage))
}

fn challenge(target: &str) -> Spend<'static> {
    Spend::new(SOURCE).param("TARGET_HASH", target)
}

fn sample() -> [u8; 32] {
    let mut p = [0u8; 32];
    for (i, b) in p.iter_mut().enumerate() {
        *b = (i as u8).wrapping_mul(7).wrapping_add(3);
    }
    p
}

#[test]
fn accepts_matching_preimage() {
    let pre = [0x42u8; 32];
    challenge(&target_for(&pre)).witness("PREIMAGE", &lit(&pre)).accepts();
}

#[test]
fn accepts_patterned_preimage() {
    let pre = sample();
    challenge(&target_for(&pre)).witness("PREIMAGE", &lit(&pre)).accepts();
}

#[test]
fn accepts_preimage_with_leading_zero_bytes() {
    let mut pre = [0u8; 32];
    pre[31] = 1;
    challenge(&target_for(&pre)).witness("PREIMAGE", &lit(&pre)).accepts();
}

#[test]
fn accepts_regardless_of_transaction_fields() {
    let pre = sample();
    let target = target_for(&pre);
    // Version, locktime, sequence, extra inputs and outputs are not constrained.
    challenge(&target).witness("PREIMAGE", &lit(&pre)).tx(Tx { version: 1, ..Default::default() }).accepts();
    challenge(&target).witness("PREIMAGE", &lit(&pre)).tx(Tx::locktime(500_000)).accepts();
    challenge(&target).witness("PREIMAGE", &lit(&pre)).tx(Tx::sequence(0)).accepts();
    let more = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        outputs: vec![],
        index: 1,
        ..Default::default()
    };
    challenge(&target).witness("PREIMAGE", &lit(&pre)).tx(more).accepts();
}

#[test]
fn rejects_wrong_preimage() {
    let pre = sample();
    let mut other = pre;
    other[0] ^= 1;
    challenge(&target_for(&pre)).witness("PREIMAGE", &lit(&other)).rejects();
}

#[test]
fn rejects_all_zero_preimage() {
    let pre = sample();
    challenge(&target_for(&pre)).witness("PREIMAGE", &lit(&[0u8; 32])).rejects();
}

#[test]
fn rejects_single_bit_flip_in_last_byte() {
    let pre = sample();
    let mut flipped = pre;
    flipped[31] ^= 0x80;
    challenge(&target_for(&pre)).witness("PREIMAGE", &lit(&flipped)).rejects();
}

#[test]
fn rejects_byte_reversed_preimage() {
    let pre = sample();
    let mut reversed = pre;
    reversed.reverse();
    challenge(&target_for(&pre)).witness("PREIMAGE", &lit(&reversed)).rejects();
}

#[test]
fn rejects_target_itself_as_preimage() {
    // The target is SHA-256(pre); presenting it as the preimage gives SHA-256(SHA-256(pre)) != target.
    let pre = sample();
    let target = sha256(&pre);
    challenge(&lit(&target)).witness("PREIMAGE", &lit(&target)).rejects();
}

#[test]
fn rejects_preimage_for_different_target() {
    let pre = sample();
    let other_target = target_for(&[0x11u8; 32]);
    challenge(&other_target).witness("PREIMAGE", &lit(&pre)).rejects();
}

#[test]
fn rejects_31_byte_witness_at_witness_stage() {
    let pre = sample();
    let short = lit(&pre[..31]);
    let failure = challenge(&target_for(&pre))
        .witness("PREIMAGE", &short)
        .run()
        .expect_err("a 31-byte witness must not be accepted");
    assert_eq!(failure.stage, "witness", "unexpected stage: {}", failure.message);
}

#[test]
fn rejects_33_byte_witness_at_witness_stage() {
    let pre = sample();
    let mut long = pre.to_vec();
    long.push(0);
    let failure = challenge(&target_for(&pre))
        .witness("PREIMAGE", &lit(&long))
        .run()
        .expect_err("a 33-byte witness must not be accepted");
    assert_eq!(failure.stage, "witness", "unexpected stage: {}", failure.message);
}

#[test]
fn missing_witness_does_not_satisfy() {
    let pre = sample();
    let failure = challenge(&target_for(&pre))
        .run()
        .expect_err("without a PREIMAGE witness the program must not accept");
    assert_eq!(failure.stage, "satisfaction", "unexpected stage: {}", failure.message);
}
