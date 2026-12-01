//! Acceptance/rejection tests for the 2-of-3 fixed-key account in simf/contract.simf.
//!
//! Fixture keys 1, 2 and 3 (secrets 1, 2, 3) are the x-only keys A, B and C:
//! 79be...1798 (G), c604...09ee5 (2G), f930...36f9 (3G). Positive cases below
//! only pass when the fixture keys really are A, B and C, so they also check
//! the literal key assignment.
mod common;

use common::{evaluate, Failure, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Witness slot `index` (0 = A, 1 = B, 2 = C): present signature by the assigned fixture key, or None.
fn valid_slot(index: usize, present: bool) -> &'static str {
    match (index, present) {
        (_, false) => "None",
        (0, true) => "Some(@SIG1)",
        (1, true) => "Some(@SIG2)",
        (2, true) => "Some(@SIG3)",
        _ => unreachable!("slot index must be 0, 1 or 2"),
    }
}

fn run(slots: [&str; 3], tx: Tx) -> Result<(), Failure> {
    evaluate(
        SOURCE,
        &[],
        &[("SIG_A", slots[0]), ("SIG_B", slots[1]), ("SIG_C", slots[2])],
        tx,
    )
}

fn assert_accepts(slots: [&str; 3], tx: Tx) {
    let result = run(slots, tx);
    assert!(result.is_ok(), "expected acceptance for {slots:?}: {result:?}");
}

fn assert_rejects(slots: [&str; 3], tx: Tx) {
    let error = run(slots, tx).unwrap_err();
    assert_eq!(
        error.stage, "execution",
        "expected policy/signature rejection for {slots:?}, got {error:?}"
    );
}

#[test]
fn every_two_present_valid_pair_accepts() {
    assert_accepts(["Some(@SIG1)", "Some(@SIG2)", "None"], Tx::default());
    assert_accepts(["Some(@SIG1)", "None", "Some(@SIG3)"], Tx::default());
    assert_accepts(["None", "Some(@SIG2)", "Some(@SIG3)"], Tx::default());
}

#[test]
fn zero_present_rejects() {
    assert_rejects(["None", "None", "None"], Tx::default());
}

#[test]
fn one_present_rejects_for_every_slot() {
    assert_rejects(["Some(@SIG1)", "None", "None"], Tx::default());
    assert_rejects(["None", "Some(@SIG2)", "None"], Tx::default());
    assert_rejects(["None", "None", "Some(@SIG3)"], Tx::default());
}

#[test]
fn three_present_valid_rejects() {
    assert_rejects(["Some(@SIG1)", "Some(@SIG2)", "Some(@SIG3)"], Tx::default());
}

#[test]
fn two_valid_plus_invalid_third_rejects() {
    assert_rejects(["Some(@SIG1)", "Some(@SIG2)", "Some(@INVALID)"], Tx::default());
    assert_rejects(["Some(@SIG1)", "Some(@INVALID)", "Some(@SIG3)"], Tx::default());
    assert_rejects(["Some(@INVALID)", "Some(@SIG2)", "Some(@SIG3)"], Tx::default());
}

#[test]
fn invalid_signature_with_fewer_than_two_valid_rejects() {
    assert_rejects(["Some(@SIG1)", "Some(@INVALID)", "None"], Tx::default());
    assert_rejects(["Some(@INVALID)", "None", "None"], Tx::default());
    assert_rejects(["None", "None", "Some(@INVALID)"], Tx::default());
}

#[test]
fn signature_under_wrong_slot_key_rejects() {
    // Key C's signature placed in slot A or B does not verify against that slot's key.
    assert_rejects(["Some(@SIG3)", "Some(@SIG2)", "None"], Tx::default());
    assert_rejects(["Some(@SIG1)", "Some(@SIG3)", "None"], Tx::default());
    // Swapped A/B signatures are valid signatures, but not for the assigned keys.
    assert_rejects(["Some(@SIG2)", "Some(@SIG1)", "None"], Tx::default());
}

#[test]
fn all_presence_subsets_follow_exact_two_rule() {
    // Every subset of the three slots, all signatures valid: accept iff exactly two are present.
    for mask in 0u8..8 {
        let slots = [
            valid_slot(0, mask & 1 != 0),
            valid_slot(1, mask & 2 != 0),
            valid_slot(2, mask & 4 != 0),
        ];
        if mask.count_ones() == 2 {
            assert_accepts(slots, Tx::default());
        } else {
            assert_rejects(slots, Tx::default());
        }
    }
}

#[test]
fn altered_output_after_signing_rejects() {
    let tampered = Tx { mutate_output_after_signing: true, ..Tx::default() };
    assert_rejects(["Some(@SIG1)", "Some(@SIG2)", "None"], tampered);
    assert_rejects(["None", "Some(@SIG2)", "Some(@SIG3)"], tampered);
}

#[test]
fn transaction_metadata_does_not_change_acceptance() {
    // Version, lock time and an extra input are committed by the signed digest; the
    // signatures are produced over the same transaction, so a valid pair still passes.
    let v1 = Tx { version: 1, ..Tx::default() };
    assert_accepts(["Some(@SIG1)", "Some(@SIG2)", "None"], v1);
    let locked = Tx { locktime: 1_000_000, ..Tx::default() };
    assert_accepts(["None", "Some(@SIG2)", "Some(@SIG3)"], locked);
    let two_inputs = Tx { other_sequence: Some(0), ..Tx::default() };
    assert_accepts(["Some(@SIG1)", "None", "Some(@SIG3)"], two_inputs);
    // And a bad third signature still rejects under those same metadata.
    assert_rejects(["Some(@SIG1)", "Some(@SIG2)", "Some(@INVALID)"], two_inputs);
}
