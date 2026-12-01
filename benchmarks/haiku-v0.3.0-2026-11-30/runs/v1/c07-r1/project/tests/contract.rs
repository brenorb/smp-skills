//! Execution tests for the two-key vault (simf/contract.simf).
//!
//! Fixture keys: @PK1 is secret 1 = generator G, whose x-only key is
//! 79be...1798 (= hot key A). @PK2 is secret 2 = 2G, x-only c604...09ee5 (= cold key B).
//! The positive tests below only pass if the hot path verifies under @PK1 and the
//! cold path verifies under @PK2, which confirms the fixture keys match A and B.

mod common;
use common::{evaluate, Failure, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Hot path witness: Left(signature).
fn hot(sig: &str, tx: Tx) -> Result<(), Failure> {
    let witness = format!("Left({sig})");
    evaluate(SOURCE, &[], &[("SPEND_PATH", witness.as_str())], tx)
}

/// Cold path witness: Right(signature).
fn cold(sig: &str, tx: Tx) -> Result<(), Failure> {
    let witness = format!("Right({sig})");
    evaluate(SOURCE, &[], &[("SPEND_PATH", witness.as_str())], tx)
}

fn hot_tx(sequence: u32) -> Tx {
    Tx { sequence, ..Tx::default() }
}

fn assert_execution_rejection(result: Result<(), Failure>, what: &str) {
    let error = match result {
        Ok(()) => panic!("{what}: expected rejection, but the spend was accepted"),
        Err(error) => error,
    };
    assert_eq!(error.stage, "execution", "{what}: unexpected failure stage: {error:?}");
}

// ---------- Hot path: hot signature (A) + aggregate relative distance >= 1000 ----------

#[test]
fn hot_accepts_distance_exactly_1000() {
    assert!(hot("@SIG1", hot_tx(1000)).is_ok());
}

#[test]
fn hot_accepts_distance_above_1000() {
    assert!(hot("@SIG1", hot_tx(1001)).is_ok());
    assert!(hot("@SIG1", hot_tx(0xffff)).is_ok());
}

#[test]
fn hot_rejects_distance_999() {
    assert_execution_rejection(hot("@SIG1", hot_tx(999)), "distance 999");
}

#[test]
fn hot_rejects_distance_zero_sequence() {
    assert_execution_rejection(hot("@SIG1", hot_tx(0)), "sequence 0");
}

#[test]
fn hot_rejects_default_final_style_sequence() {
    // 0xfffffffe has bit22 set (time-based), so its block distance is zero.
    assert_execution_rejection(hot("@SIG1", Tx::default()), "sequence 0xfffffffe");
}

#[test]
fn hot_rejects_disabled_sequence_with_distance() {
    // bit31 disables relative lock; low 16 bits alone must not count.
    assert_execution_rejection(hot("@SIG1", hot_tx(0x8000_0000 | 1000)), "disable flag set");
}

#[test]
fn hot_rejects_time_based_sequence_with_value() {
    // bit22 selects 512-second units; the block distance is zero.
    assert_execution_rejection(hot("@SIG1", hot_tx(0x0040_0000 | 2000)), "time-based sequence");
}

#[test]
fn hot_rejects_version_1_even_with_distance() {
    let tx = Tx { version: 1, ..hot_tx(1000) };
    assert_execution_rejection(hot("@SIG1", tx), "version 1");
}

#[test]
fn hot_accepts_other_input_satisfying_distance() {
    // Aggregate behavior (C05): own input has distance 0, another input has 1000.
    let tx = Tx { other_sequence: Some(1000), ..hot_tx(0) };
    assert!(hot("@SIG1", tx).is_ok());
}

#[test]
fn hot_uses_maximum_over_inputs() {
    // Own 999 plus another input 1000: the maximum is 1000, accepted.
    let accepted = Tx { other_sequence: Some(1000), ..hot_tx(999) };
    assert!(hot("@SIG1", accepted).is_ok());
    // Own 500 plus another input 999: the maximum is 999, rejected.
    let rejected = Tx { other_sequence: Some(999), ..hot_tx(500) };
    assert_execution_rejection(hot("@SIG1", rejected), "max 999 across inputs");
}

#[test]
fn hot_ignores_other_inputs_disabled_or_time_based() {
    let disabled = Tx { other_sequence: Some(0x8000_0000 | 5000), ..hot_tx(0) };
    assert_execution_rejection(hot("@SIG1", disabled), "other input disabled");
    let time_based = Tx { other_sequence: Some(0x0040_0000 | 5000), ..hot_tx(0) };
    assert_execution_rejection(hot("@SIG1", time_based), "other input time-based");
}

#[test]
fn hot_rejects_invalid_signature_with_distance() {
    assert_execution_rejection(hot("@INVALID", hot_tx(1000)), "invalid hot signature");
}

#[test]
fn hot_rejects_cold_key_signature() {
    assert_execution_rejection(hot("@SIG2", hot_tx(1000)), "cold signature on hot path");
}

#[test]
fn hot_rejects_output_changed_after_signing() {
    let tx = Tx { mutate_output_after_signing: true, ..hot_tx(1000) };
    assert_execution_rejection(hot("@SIG1", tx), "output mutated after signing");
}

// ---------- Cold path: cold signature (B), no time check ----------

#[test]
fn cold_accepts_without_any_distance() {
    assert!(cold("@SIG2", Tx::default()).is_ok());
    assert!(cold("@SIG2", hot_tx(0)).is_ok());
    assert!(cold("@SIG2", hot_tx(0x8000_0000)).is_ok());
    assert!(cold("@SIG2", hot_tx(0x0040_0000 | 2000)).is_ok());
}

#[test]
fn cold_accepts_version_1() {
    let tx = Tx { version: 1, ..hot_tx(0) };
    assert!(cold("@SIG2", tx).is_ok());
}

#[test]
fn cold_rejects_hot_key_signature() {
    assert_execution_rejection(cold("@SIG1", Tx::default()), "hot signature on cold path");
}

#[test]
fn cold_rejects_invalid_signature() {
    assert_execution_rejection(cold("@INVALID", Tx::default()), "invalid cold signature");
}

#[test]
fn cold_rejects_output_changed_after_signing() {
    let tx = Tx { mutate_output_after_signing: true, ..Tx::default() };
    assert_execution_rejection(cold("@SIG2", tx), "output mutated after signing");
}

// ---------- Witness shape ----------

#[test]
fn missing_spend_path_witness_is_rejected_at_satisfaction() {
    let error = evaluate(SOURCE, &[], &[], hot_tx(1000)).unwrap_err();
    assert_eq!(error.stage, "satisfaction", "unexpected failure: {error:?}");
}
