mod common;
use common::{evaluate, Failure, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Hot key A and cold key B (sample literals). Fixture @PK1 / @PK2 are the
// secret-key 1 and 2 x-only keys; @SIG1 / @SIG2 sign with those keys. The
// acceptance tests below therefore also confirm that A == key 1 and B == key 2.
const HOT: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const COLD: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

// Sequence encodings (BIP68).
const SEQ_HEIGHT_1000: u32 = 1000; // enabled, height units, distance 1000
const SEQ_HEIGHT_999: u32 = 999;
const SEQ_HEIGHT_1001: u32 = 1001;
const SEQ_TIME_1000: u32 = (1 << 22) | 1000; // enabled, time units
const SEQ_DISABLED_1000: u32 = (1 << 31) | 1000; // disable flag set
const SEQ_FINAL: u32 = 0xffff_ffff;

fn run(path: &str, tx: Tx) -> Result<(), Failure> {
    evaluate(
        SOURCE,
        &[("HOT_KEY", HOT), ("COLD_KEY", COLD)],
        &[("SPEND_PATH", path)],
        tx,
    )
}

fn accepts(path: &str, tx: Tx) {
    if let Err(e) = run(path, tx) {
        panic!("expected acceptance, got {e:?}");
    }
}

fn rejects(path: &str, tx: Tx) {
    let e = run(path, tx).expect_err("expected rejection, but the spend was accepted");
    assert_eq!(e.stage, "execution", "unexpected failure stage: {e:?}");
}

fn with_seq(sequence: u32) -> Tx {
    Tx { sequence, ..Tx::default() }
}

// ---------- Hot path: hot signature AND aggregate distance >= 1000 ----------

#[test]
fn hot_accepts_valid_sig_at_1000() {
    accepts("Left(@SIG1)", with_seq(SEQ_HEIGHT_1000));
}

#[test]
fn hot_accepts_valid_sig_above_1000() {
    accepts("Left(@SIG1)", with_seq(SEQ_HEIGHT_1001));
}

#[test]
fn hot_rejects_distance_below_1000() {
    rejects("Left(@SIG1)", with_seq(SEQ_HEIGHT_999));
}

#[test]
fn hot_rejects_final_sequence_zero_distance() {
    rejects("Left(@SIG1)", Tx::default());
}

#[test]
fn hot_rejects_disabled_sequence_even_with_distance_bits() {
    rejects("Left(@SIG1)", with_seq(SEQ_DISABLED_1000));
}

#[test]
fn hot_rejects_time_based_sequence() {
    // Time units are excluded from the aggregate block distance.
    rejects("Left(@SIG1)", with_seq(SEQ_TIME_1000));
}

#[test]
fn hot_rejects_version_1_even_with_distance() {
    rejects(
        "Left(@SIG1)",
        Tx { version: 1, ..with_seq(SEQ_HEIGHT_1000) },
    );
}

#[test]
fn hot_accepts_when_another_input_supplies_distance() {
    // C05 aggregate behavior: the current input is final, another input has 1000.
    accepts(
        "Left(@SIG1)",
        Tx { sequence: SEQ_FINAL, other_sequence: Some(SEQ_HEIGHT_1000), ..Tx::default() },
    );
}

#[test]
fn hot_accepts_when_current_input_is_below_but_other_is_1000() {
    accepts(
        "Left(@SIG1)",
        Tx { sequence: SEQ_HEIGHT_999, other_sequence: Some(SEQ_HEIGHT_1000), ..Tx::default() },
    );
}

#[test]
fn hot_rejects_when_other_input_is_below_1000() {
    rejects(
        "Left(@SIG1)",
        Tx { sequence: SEQ_FINAL, other_sequence: Some(SEQ_HEIGHT_999), ..Tx::default() },
    );
}

#[test]
fn hot_rejects_when_other_input_is_time_based() {
    rejects(
        "Left(@SIG1)",
        Tx { sequence: SEQ_FINAL, other_sequence: Some(SEQ_TIME_1000), ..Tx::default() },
    );
}

#[test]
fn hot_rejects_cold_signature_on_hot_branch() {
    rejects("Left(@SIG2)", with_seq(SEQ_HEIGHT_1000));
}

#[test]
fn hot_rejects_invalid_signature() {
    rejects("Left(@INVALID)", with_seq(SEQ_HEIGHT_1000));
}

#[test]
fn hot_rejects_output_mutated_after_signing() {
    rejects(
        "Left(@SIG1)",
        Tx { mutate_output_after_signing: true, ..with_seq(SEQ_HEIGHT_1000) },
    );
}

// ---------- Cold path: cold signature only, no time check ----------

#[test]
fn cold_accepts_with_final_sequence() {
    accepts("Right(@SIG2)", Tx::default());
}

#[test]
fn cold_accepts_version_1_no_lock() {
    accepts("Right(@SIG2)", Tx { version: 1, ..Tx::default() });
}

#[test]
fn cold_accepts_zero_and_short_distance() {
    accepts("Right(@SIG2)", with_seq(0));
    accepts("Right(@SIG2)", with_seq(SEQ_HEIGHT_999));
}

#[test]
fn cold_accepts_time_based_sequence() {
    accepts("Right(@SIG2)", with_seq(SEQ_TIME_1000));
}

#[test]
fn cold_rejects_hot_signature_on_cold_branch() {
    rejects("Right(@SIG1)", Tx::default());
}

#[test]
fn cold_rejects_invalid_signature() {
    rejects("Right(@INVALID)", Tx::default());
}

#[test]
fn cold_rejects_output_mutated_after_signing() {
    rejects(
        "Right(@SIG2)",
        Tx { mutate_output_after_signing: true, ..Tx::default() },
    );
}

// ---------- Key literal binding ----------

#[test]
fn fixture_keys_match_literal_keys() {
    // Fixture keys 1 and 2 must be exactly A and B for the literal-based tests to mean anything.
    let hot_ok = evaluate(
        SOURCE,
        &[("HOT_KEY", HOT), ("COLD_KEY", COLD)],
        &[("SPEND_PATH", "Left(@SIG1)")],
        with_seq(SEQ_HEIGHT_1000),
    );
    assert!(hot_ok.is_ok(), "hot key A is not fixture key 1: {hot_ok:?}");
    let cold_ok = evaluate(
        SOURCE,
        &[("HOT_KEY", HOT), ("COLD_KEY", COLD)],
        &[("SPEND_PATH", "Right(@SIG2)")],
        Tx::default(),
    );
    assert!(cold_ok.is_ok(), "cold key B is not fixture key 2: {cold_ok:?}");
}
