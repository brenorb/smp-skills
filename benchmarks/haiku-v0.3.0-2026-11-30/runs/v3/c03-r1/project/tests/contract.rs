//! Execution tests for the 2-of-3 shared account over fixed keys A, B and C.
//! Each test runs the compiled program in a real Elements transaction environment with
//! real BIP340 signatures over the native sig_all_hash.
mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

const NONE: &str = "None";
const S1: &str = "Some(@SIG1)";
const S2: &str = "Some(@SIG2)";
const S3: &str = "Some(@SIG3)";
const INVALID: &str = "Some(@INVALID)";

/// Spend with the three slots set in order A, B, C. Test key 1 is A, 2 is B and 3 is C.
fn spend(a: &str, b: &str, c: &str) -> Spend<'static> {
    Spend::new(SOURCE).witness("SIG_A", a).witness("SIG_B", b).witness("SIG_C", c)
}

#[test]
fn test_keys_are_the_fixed_literals() {
    assert_eq!(common::pubkey(1), "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
    assert_eq!(common::pubkey(2), "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5");
    assert_eq!(common::pubkey(3), "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9");
}

// ---- Acceptance: exactly two valid signatures, every pair of slots ----

#[test]
fn accepts_a_and_b() {
    spend(S1, S2, NONE).accepts();
}

#[test]
fn accepts_a_and_c() {
    spend(S1, NONE, S3).accepts();
}

#[test]
fn accepts_b_and_c() {
    spend(NONE, S2, S3).accepts();
}

#[test]
fn accepts_pair_with_other_transaction_fields() {
    // The signatures cover this transaction, so the same variant is signed and executed.
    spend(S1, S2, NONE).tx(Tx { version: 1, locktime: 0, ..Default::default() }).accepts();
    spend(S1, NONE, S3).tx(Tx::locktime(500)).accepts();
    spend(NONE, S2, S3).tx(Tx::sequence(0)).accepts();
    let more_outputs = Tx {
        outputs: vec![Output::default(), Output { amount: 5, ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    spend(S1, S2, NONE).tx(more_outputs).accepts();
}

#[test]
fn accepts_pair_when_another_input_executes() {
    let two_inputs = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        index: 1,
        ..Default::default()
    };
    spend(S1, NONE, S3).tx(two_inputs).accepts();
}

// ---- Rejection: presence counts other than two ----

#[test]
fn rejects_zero_signatures() {
    spend(NONE, NONE, NONE).rejects();
}

#[test]
fn rejects_one_signature_in_each_slot() {
    spend(S1, NONE, NONE).rejects();
    spend(NONE, S2, NONE).rejects();
    spend(NONE, NONE, S3).rejects();
}

#[test]
fn rejects_three_signatures() {
    spend(S1, S2, S3).rejects();
}

// ---- Rejection: a present invalid signature rejects even with two valid ones ----

#[test]
fn rejects_two_valid_plus_invalid_third() {
    spend(S1, S2, INVALID).rejects();
}

#[test]
fn rejects_two_valid_plus_invalid_first() {
    spend(INVALID, S2, S3).rejects();
}

#[test]
fn rejects_two_valid_plus_invalid_second() {
    spend(S1, INVALID, S3).rejects();
}

#[test]
fn rejects_single_invalid_signature() {
    spend(INVALID, NONE, NONE).rejects();
}

#[test]
fn rejects_all_invalid_signatures() {
    spend(INVALID, INVALID, NONE).rejects();
}

// ---- Rejection: a valid signature from the wrong key for its slot ----

#[test]
fn rejects_key_b_signature_in_slot_a() {
    spend("Some(@SIG2)", S2, NONE).rejects();
}

#[test]
fn rejects_key_c_signature_in_slot_b() {
    spend(S1, "Some(@SIG3)", NONE).rejects();
}

#[test]
fn rejects_key_a_signature_in_slot_c_with_valid_pair() {
    spend(S1, S2, "Some(@SIG1)").rejects();
}

#[test]
fn rejects_same_key_in_two_slots() {
    spend(S1, S1, NONE).rejects();
}

// ---- Signature coverage: signatures commit to the transaction they authorize ----

#[test]
fn rejects_signatures_for_a_different_output_set() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    spend(S1, S2, NONE).signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn rejects_signatures_for_a_different_input_set() {
    let more = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    spend(S1, S2, NONE).signed_tx(Tx::default()).tx(more).rejects();
}

#[test]
fn rejects_signatures_for_a_different_locktime() {
    spend(S1, S2, NONE).signed_tx(Tx::default()).tx(Tx::locktime(7)).rejects();
}
