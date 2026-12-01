mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Test secrets 1, 2, 3 are the sample keys A, B, C of the request.
const A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const C: &str = "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9";

fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
}

/// Cooperation with three optional slots (A, B, C), each a literal such as `Some(@SIG1)` or `None`.
fn coop(a: &str, b: &str, c: &str) -> Spend<'static> {
    spend().witness("PATH", &format!("Left(({a}, {b}, {c}))"))
}

/// Recovery with the sender signature literal, such as `@SIG1`.
fn recover(sig: &str) -> Spend<'static> {
    spend().witness("PATH", &format!("Right({sig})"))
}

/// Two inputs; `index` is the executing input.
fn two_inputs(index: usize, first: u32, second: u32) -> Tx {
    Tx {
        inputs: vec![
            Input { sequence: first, ..Default::default() },
            Input { txid: [9; 32], sequence: second, ..Default::default() },
        ],
        index,
        ..Default::default()
    }
}

#[test]
fn sample_keys_match_test_secrets() {
    assert_eq!(common::pubkey(1), A);
    assert_eq!(common::pubkey(2), B);
    assert_eq!(common::pubkey(3), C);
}

// ---------- Cooperation: exactly two valid present signatures ----------

#[test]
fn coop_sender_and_recipient_accepts() {
    coop("Some(@SIG1)", "Some(@SIG2)", "None").accepts();
}

#[test]
fn coop_sender_and_escrow_accepts() {
    coop("Some(@SIG1)", "None", "Some(@SIG3)").accepts();
}

#[test]
fn coop_recipient_and_escrow_accepts() {
    coop("None", "Some(@SIG2)", "Some(@SIG3)").accepts();
}

#[test]
fn coop_accepts_with_any_locktime_and_sequence() {
    coop("Some(@SIG1)", "Some(@SIG2)", "None").tx(Tx::locktime(5_000)).accepts();
    coop("Some(@SIG1)", "Some(@SIG2)", "None").tx(Tx::sequence(0)).accepts();
    coop("Some(@SIG1)", "Some(@SIG2)", "None")
        .tx(Tx { version: 1, ..Tx::sequence(0xffff_ffff) })
        .accepts();
}

#[test]
fn coop_accepts_with_extra_input_when_signed() {
    let more = two_inputs(0, 0xffff_fffe, 0);
    coop("Some(@SIG1)", "Some(@SIG2)", "None").signed_tx(more.clone()).tx(more).accepts();
}

#[test]
fn coop_signature_covers_outputs() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    coop("Some(@SIG1)", "Some(@SIG2)", "None").signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn coop_signature_covers_every_input() {
    let more = two_inputs(0, 0xffff_fffe, 0);
    coop("Some(@SIG1)", "Some(@SIG2)", "None").signed_tx(Tx::default()).tx(more).rejects();
}

#[test]
fn coop_one_signature_rejects() {
    coop("Some(@SIG1)", "None", "None").rejects();
    coop("None", "Some(@SIG2)", "None").rejects();
    coop("None", "None", "Some(@SIG3)").rejects();
}

#[test]
fn coop_no_signature_rejects() {
    coop("None", "None", "None").rejects();
}

#[test]
fn coop_three_signatures_rejects() {
    coop("Some(@SIG1)", "Some(@SIG2)", "Some(@SIG3)").rejects();
}

#[test]
fn coop_invalid_present_extra_signature_rejects() {
    // Two valid signatures plus one invalid present slot must reject.
    coop("Some(@SIG1)", "Some(@SIG2)", "Some(@INVALID)").rejects();
    coop("Some(@SIG1)", "Some(@INVALID)", "None").rejects();
    coop("Some(@INVALID)", "Some(@SIG2)", "None").rejects();
}

#[test]
fn coop_valid_signature_in_wrong_slot_rejects() {
    // Slot order is A, B, C: B's signature in slot A is invalid for A.
    coop("Some(@SIG2)", "Some(@SIG1)", "None").rejects();
    coop("Some(@SIG3)", "None", "Some(@SIG1)").rejects();
}

#[test]
fn coop_outsider_signature_rejects() {
    coop("Some(@SIG1)", "Some(@SIG4)", "None").rejects();
    coop("Some(@SIG4)", "Some(@SIG5)", "None").rejects();
}

// ---------- Recovery: sender A, aggregate relative distance >= 1000 ----------

#[test]
fn recovery_own_input_distance_1000_accepts() {
    recover("@SIG1").tx(Tx::sequence(1000)).accepts();
}

#[test]
fn recovery_distance_boundary() {
    recover("@SIG1").tx(Tx::sequence(999)).rejects();
    recover("@SIG1").tx(Tx::sequence(1000)).accepts();
    recover("@SIG1").tx(Tx::sequence(1001)).accepts();
    recover("@SIG1").tx(Tx::sequence(65_535)).accepts();
}

#[test]
fn recovery_version_below_two_rejects() {
    recover("@SIG1").tx(Tx { version: 1, ..Tx::sequence(1000) }).rejects();
    recover("@SIG1").tx(Tx { version: 0, ..Tx::sequence(1000) }).rejects();
}

#[test]
fn recovery_disabled_sequence_rejects() {
    recover("@SIG1").tx(Tx::sequence(0x8000_0000 | 1000)).rejects();
    recover("@SIG1").tx(Tx::sequence(0xffff_ffff)).rejects();
}

#[test]
fn recovery_time_based_sequence_rejects() {
    // Bit 22 set: the 16-bit value is a time, not a block distance.
    recover("@SIG1").tx(Tx::sequence(0x0040_0000 | 1000)).rejects();
    recover("@SIG1").tx(Tx::sequence(0x0040_0000 | 5000)).rejects();
}

#[test]
fn recovery_uses_low_16_bits_only() {
    // Bit 16 set, low 16 bits = 1000: qualifying distance is 1000.
    recover("@SIG1").tx(Tx::sequence(0x0001_03e8)).accepts();
    // Bit 16 set, low 16 bits = 999: rejects.
    recover("@SIG1").tx(Tx::sequence(0x0001_03e7)).rejects();
}

#[test]
fn recovery_other_input_satisfies_distance() {
    // Executing input is final; another input carries distance 1500.
    recover("@SIG1").tx(two_inputs(0, 0xffff_ffff, 1500)).accepts();
    // Executing input is the second one with distance 0; the first carries 1000.
    recover("@SIG1").tx(two_inputs(1, 1000, 0)).accepts();
}

#[test]
fn recovery_current_input_age_is_not_checked() {
    // Current input has no relative lock at all; another input supplies the distance.
    recover("@SIG1").tx(two_inputs(0, 0, 1000)).accepts();
}

#[test]
fn recovery_aggregate_is_maximum_over_inputs() {
    // A qualifying 1200 beside a time-based value still passes.
    recover("@SIG1").tx(two_inputs(0, 0x0040_0000 | 5000, 1200)).accepts();
    // Only a qualifying 500 with a final input: below the threshold.
    recover("@SIG1").tx(two_inputs(0, 0xffff_ffff, 500)).rejects();
    // Qualifying 500 beside a disabled input carrying a large value: still below.
    recover("@SIG1").tx(two_inputs(0, 0x8000_0000 | 9000, 500)).rejects();
}

#[test]
fn recovery_other_input_time_based_or_disabled_does_not_count() {
    recover("@SIG1").tx(two_inputs(0, 0xffff_ffff, 0x0040_0000 | 1500)).rejects();
    recover("@SIG1").tx(two_inputs(0, 0xffff_ffff, 0x8000_0000 | 1500)).rejects();
}

#[test]
fn recovery_wrong_signer_rejects() {
    recover("@SIG2").tx(Tx::sequence(1000)).rejects();
    recover("@SIG3").tx(Tx::sequence(1000)).rejects();
    recover("@SIG4").tx(Tx::sequence(1000)).rejects();
}

#[test]
fn recovery_invalid_signature_rejects() {
    recover("@INVALID").tx(Tx::sequence(1000)).rejects();
}

#[test]
fn recovery_escrow_key_has_no_unilateral_path() {
    recover("@SIG3").tx(Tx::sequence(1000)).rejects();
}

#[test]
fn recovery_signature_covers_outputs() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Tx::sequence(1000)
    };
    recover("@SIG1").signed_tx(Tx::sequence(1000)).tx(changed).rejects();
}

// ---------- Path selection ----------

#[test]
fn escrow_key_alone_cannot_take_either_path() {
    coop("None", "None", "Some(@SIG3)").rejects();
    recover("@SIG3").rejects();
}

#[test]
fn single_sender_signature_is_not_a_cooperation() {
    // Recovery's sender signature in a cooperation slot is one signature, not two.
    coop("Some(@SIG1)", "None", "None").tx(Tx::sequence(1000)).rejects();
}
