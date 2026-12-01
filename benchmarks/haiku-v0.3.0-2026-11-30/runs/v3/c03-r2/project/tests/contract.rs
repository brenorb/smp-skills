mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

const KEY_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const KEY_B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const KEY_C: &str = "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9";

const NONE: &str = "None";
const VALID_A: &str = "Some(@SIG1)";
const VALID_B: &str = "Some(@SIG2)";
const VALID_C: &str = "Some(@SIG3)";
const INVALID: &str = "Some(@INVALID)";

/// Base spend: all three slots set explicitly, so each case states its full witness.
fn spend(a: &str, b: &str, c: &str) -> Spend<'static> {
    Spend::new(SOURCE).witness("SIG_A", a).witness("SIG_B", b).witness("SIG_C", c)
}

#[test]
fn fixed_keys_are_test_keys_one_two_three() {
    assert_eq!(common::pubkey(1), KEY_A);
    assert_eq!(common::pubkey(2), KEY_B);
    assert_eq!(common::pubkey(3), KEY_C);
}

// ---- acceptance: exactly two present, both valid ----

#[test]
fn slots_a_and_b_accept() {
    spend(VALID_A, VALID_B, NONE).accepts();
}

#[test]
fn slots_a_and_c_accept() {
    spend(VALID_A, NONE, VALID_C).accepts();
}

#[test]
fn slots_b_and_c_accept() {
    spend(NONE, VALID_B, VALID_C).accepts();
}

#[test]
fn acceptance_is_unaffected_by_unrequested_fields() {
    // Other outputs, amounts, version, locktime, sequences and extra inputs are not restricted.
    let other = Tx {
        version: 1,
        locktime: 123_456,
        inputs: vec![Input::default(), Input { txid: [9; 32], vout: 3, sequence: 0, ..Default::default() }],
        outputs: vec![Output { amount: 5, ..Default::default() }, Output::fee(42)],
        index: 1,
        ..Default::default()
    };
    spend(VALID_A, NONE, VALID_C).tx(other.clone()).accepts();
    spend(NONE, VALID_B, VALID_C).signed_tx(other.clone()).tx(other).accepts();
}

// ---- rejection: wrong number of present signatures ----

#[test]
fn zero_signatures_reject() {
    spend(NONE, NONE, NONE).rejects();
}

#[test]
fn one_signature_rejects() {
    spend(VALID_A, NONE, NONE).rejects();
    spend(NONE, VALID_B, NONE).rejects();
    spend(NONE, NONE, VALID_C).rejects();
}

#[test]
fn three_signatures_reject() {
    spend(VALID_A, VALID_B, VALID_C).rejects();
}

// ---- rejection: invalid or misassigned signatures ----

#[test]
fn two_valid_plus_invalid_third_rejects() {
    spend(VALID_A, VALID_B, INVALID).rejects();
    spend(VALID_A, INVALID, VALID_C).rejects();
    spend(INVALID, VALID_B, VALID_C).rejects();
}

#[test]
fn two_valid_plus_invalid_third_rejects_even_when_all_slots_present() {
    spend(VALID_A, INVALID, INVALID).rejects();
    spend(INVALID, INVALID, INVALID).rejects();
}

#[test]
fn only_invalid_signatures_reject() {
    spend(INVALID, INVALID, NONE).rejects();
    spend(INVALID, NONE, NONE).rejects();
}

#[test]
fn signature_from_wrong_key_rejects() {
    // Slot A must be signed by key A (secret 1); key B's signature in slot A is invalid.
    spend("Some(@SIG2)", VALID_B, NONE).rejects();
    // Key A's signature in slot C is invalid for key C.
    spend(VALID_A, NONE, "Some(@SIG1)").rejects();
    // Key C's signature in slot B is invalid for key B.
    spend(NONE, "Some(@SIG3)", VALID_C).rejects();
}

#[test]
fn signature_over_another_transaction_rejects() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    spend(VALID_A, VALID_B, NONE).signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn signatures_cover_every_input() {
    let more = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    spend(VALID_A, VALID_B, NONE).signed_tx(Tx::default()).tx(more.clone()).rejects();
    spend(VALID_A, VALID_B, NONE).tx(more).accepts();
}
