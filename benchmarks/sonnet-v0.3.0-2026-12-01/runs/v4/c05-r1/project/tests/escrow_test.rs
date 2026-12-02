mod common;
use common::{Input, Spend, Tx, pubkey};

const SOURCE: &str = include_str!("../simf/contract.simf");
const A: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const B: &str = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const C: &str = "f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9";

// The fixed keys B and C have unknown secrets; for tests, swap them for the keys of
// test secrets 2 and 3. A is already the key of secret 1. Verified below.
fn test_source() -> String {
    let bare = |n: usize| pubkey(n).trim_start_matches("0x").to_string();
    SOURCE.replace(B, &bare(2)).replace(C, &bare(3))
}

fn spend(witness: &str) -> Spend<'static> {
    let src: &'static str = Box::leak(test_source().into_boxed_str());
    Spend::new(src).witness("PATH", witness)
}

fn seq(n: u32) -> Tx {
    Tx::sequence(n)
}

#[test]
fn secret_one_is_key_a() {
    assert_eq!(pubkey(1).trim_start_matches("0x"), A);
    assert!(SOURCE.contains(B) && SOURCE.contains(C));
}

#[test]
fn cooperation_pairs_accepted() {
    spend("Left((Some(@SIG1), Some(@SIG2), None))").accepts();
    spend("Left((Some(@SIG1), None, Some(@SIG3)))").accepts();
    spend("Left((None, Some(@SIG2), Some(@SIG3)))").accepts();
}

#[test]
fn cooperation_has_no_time_restriction() {
    // sequence 0, locktime 0, version 1: still fine.
    let tx = Tx { version: 1, ..seq(0) };
    spend("Left((Some(@SIG1), Some(@SIG2), None))").tx(tx.clone()).signed_tx(tx).accepts();
    spend("Left((None, Some(@SIG2), Some(@SIG3)))").tx(seq(0)).accepts();
}

#[test]
fn cooperation_count_must_be_exactly_two() {
    spend("Left((None, None, None))").rejects();
    spend("Left((Some(@SIG1), None, None))").rejects();
    spend("Left((None, Some(@SIG2), None))").rejects();
    spend("Left((None, None, Some(@SIG3)))").rejects();
    spend("Left((Some(@SIG1), Some(@SIG2), Some(@SIG3)))").rejects();
}

#[test]
fn cooperation_verifies_every_supplied_signature() {
    spend("Left((Some(@INVALID), Some(@SIG2), None))").rejects();
    spend("Left((Some(@SIG1), Some(@INVALID), None))").rejects();
    spend("Left((None, Some(@SIG2), Some(@INVALID)))").rejects();
    // invalid third signature alongside two valid ones
    spend("Left((Some(@SIG1), Some(@SIG2), Some(@INVALID)))").rejects();
    // both present but invalid
    spend("Left((Some(@INVALID), None, Some(@INVALID)))").rejects();
}

#[test]
fn cooperation_slots_are_bound_to_their_keys() {
    // Signatures in the wrong slot / from the wrong key fail.
    spend("Left((Some(@SIG2), Some(@SIG1), None))").rejects();
    spend("Left((Some(@SIG1), Some(@SIG3), None))").rejects();
    spend("Left((Some(@SIG1), None, Some(@SIG2)))").rejects();
    spend("Left((Some(@SIG4), Some(@SIG2), None))").rejects();
}

#[test]
fn recovery_boundary() {
    spend("Right(@SIG1)").tx(seq(1000)).accepts();
    spend("Right(@SIG1)").tx(seq(1001)).accepts();
    spend("Right(@SIG1)").tx(seq(0xffff)).accepts();
    spend("Right(@SIG1)").tx(seq(999)).rejects();
    spend("Right(@SIG1)").tx(seq(0)).rejects();
}

#[test]
fn recovery_only_low_16_bits_count() {
    // 0x00010000 has low 16 bits = 0.
    spend("Right(@SIG1)").tx(seq(0x0001_0000)).rejects();
    spend("Right(@SIG1)").tx(seq(0x0001_03e8)).accepts();
}

#[test]
fn recovery_ignores_disabled_and_time_based_sequences() {
    spend("Right(@SIG1)").tx(seq(0x8000_03e8)).rejects();
    spend("Right(@SIG1)").tx(seq(0x0040_03e8)).rejects();
    spend("Right(@SIG1)").tx(seq(0xffff_ffff)).rejects();
}

#[test]
fn recovery_needs_version_two() {
    spend("Right(@SIG1)").tx(Tx { version: 1, ..seq(1000) }).rejects();
    spend("Right(@SIG1)").tx(Tx { version: 2, ..seq(1000) }).accepts();
    spend("Right(@SIG1)").tx(Tx { version: 3, ..seq(1000) }).accepts();
}

#[test]
fn recovery_may_be_satisfied_by_another_input() {
    let other = Input { txid: [9; 32], sequence: 1000, ..Default::default() };
    let current = Input { sequence: 0, ..Default::default() };
    let tx = Tx { inputs: vec![current.clone(), other.clone()], index: 0, ..Default::default() };
    spend("Right(@SIG1)").tx(tx).accepts();
    // Current input is old enough but the other input has the max: still aggregate max.
    let tx = Tx { inputs: vec![current.clone(), Input { sequence: 999, ..other.clone() }], index: 0, ..Default::default() };
    spend("Right(@SIG1)").tx(tx).rejects();
    // Another input with disabled bit does not count even with a big distance.
    let tx = Tx { inputs: vec![current, Input { sequence: 0x8000_03e8, ..other }], index: 0, ..Default::default() };
    spend("Right(@SIG1)").tx(tx).rejects();
}

#[test]
fn recovery_requires_sender_signature() {
    spend("Right(@SIG2)").tx(seq(1000)).rejects();
    spend("Right(@SIG3)").tx(seq(1000)).rejects();
    spend("Right(@INVALID)").tx(seq(1000)).rejects();
}

#[test]
fn signatures_cover_the_transaction() {
    let more = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    spend("Left((Some(@SIG1), Some(@SIG2), None))").signed_tx(Tx::default()).tx(more.clone()).rejects();
    spend("Right(@SIG1)").signed_tx(Tx::default()).tx(more).rejects();
}

#[test]
fn escrow_has_no_unilateral_path() {
    spend("Left((None, None, Some(@SIG3)))").rejects();
    spend("Right(@SIG3)").tx(seq(5000)).rejects();
}
