//! Offline execution tests for the two-path vault in simf/contract.simf.
//!
//! Hot path:  Left(sig by HOT_KEY) with aggregate relative distance >= 1000 (C05 jet).
//! Cold path: Right(sig by COLD_KEY), no time check.
//!
//! HOT_KEY = A (fixture secret 1), COLD_KEY = B (fixture secret 2). Acceptance of
//! the hot/cold positive cases below implicitly confirms that these literals are
//! the x-only keys of fixture secrets 1 and 2.

mod common;
use common::{evaluate, Failure, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
const HOT: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const COLD: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

fn run(path: &str, tx: Tx) -> Result<(), Failure> {
    evaluate(
        SOURCE,
        &[("HOT_KEY", HOT), ("COLD_KEY", COLD)],
        &[("SPEND_PATH", path)],
        tx,
    )
}

fn accept(path: &str, tx: Tx) {
    if let Err(e) = run(path, tx) {
        panic!("expected acceptance for {path} with {tx:?}, got {e:?}");
    }
}

fn reject(path: &str, tx: Tx) {
    match run(path, tx) {
        Ok(()) => panic!("expected rejection for {path} with {tx:?}"),
        Err(e) => assert_eq!(e.stage, "execution", "unexpected failure stage: {e:?}"),
    }
}

fn seq(sequence: u32) -> Tx {
    Tx { sequence, ..Tx::default() }
}

// ---------- hot path: signature by A plus aggregate distance >= 1000 ----------

#[test]
fn hot_accepts_distance_exactly_1000() {
    accept("Left(@SIG1)", seq(1000));
}

#[test]
fn hot_accepts_distance_above_1000() {
    accept("Left(@SIG1)", seq(1500));
    accept("Left(@SIG1)", seq(0xffff));
}

#[test]
fn hot_rejects_distance_999() {
    reject("Left(@SIG1)", seq(999));
}

#[test]
fn hot_rejects_zero_distance() {
    reject("Left(@SIG1)", seq(0));
}

#[test]
fn hot_rejects_disabled_sequence_even_with_distance_field() {
    // bit31 set: BIP68 disabled, low bits ignored.
    reject("Left(@SIG1)", seq(0x8000_03e8));
}

#[test]
fn hot_rejects_time_based_sequence() {
    // bit22 set: time units, excluded from the block distance aggregate.
    reject("Left(@SIG1)", seq(0x0040_03e8));
}

#[test]
fn hot_uses_low_16_bits_of_sequence() {
    // Bits 16..21 are outside the low-16-bit distance field; distance is 1000.
    accept("Left(@SIG1)", seq(0x0001_03e8));
}

#[test]
fn hot_accepts_distance_from_another_input() {
    // Aggregate behaviour: the current input has distance 0, another input has 1000.
    let tx = Tx { sequence: 0, other_sequence: Some(1000), ..Tx::default() };
    accept("Left(@SIG1)", tx);
}

#[test]
fn hot_aggregate_takes_maximum_across_inputs() {
    let tx = Tx { sequence: 1000, other_sequence: Some(2000), ..Tx::default() };
    accept("Left(@SIG1)", tx);
    let tx = Tx { sequence: 999, other_sequence: Some(1000), ..Tx::default() };
    accept("Left(@SIG1)", tx);
}

#[test]
fn hot_rejects_when_other_inputs_are_below_1000() {
    let tx = Tx { sequence: 999, other_sequence: Some(998), ..Tx::default() };
    reject("Left(@SIG1)", tx);
}

#[test]
fn hot_ignores_other_input_time_based_or_disabled_sequences() {
    let tx = Tx { sequence: 0, other_sequence: Some(0x0040_ffff), ..Tx::default() };
    reject("Left(@SIG1)", tx);
    let tx = Tx { sequence: 0, other_sequence: Some(0x8000_ffff), ..Tx::default() };
    reject("Left(@SIG1)", tx);
}

#[test]
fn hot_rejects_version_1_transactions() {
    // Aggregate distance is zero for version below 2.
    let tx = Tx { version: 1, sequence: 1000, ..Tx::default() };
    reject("Left(@SIG1)", tx);
    let tx = Tx { version: 1, sequence: 0, other_sequence: Some(1000), ..Tx::default() };
    reject("Left(@SIG1)", tx);
}

#[test]
fn hot_rejects_invalid_signature() {
    reject("Left(@INVALID)", seq(1000));
}

#[test]
fn hot_rejects_cold_key_signature() {
    reject("Left(@SIG2)", seq(1000));
}

#[test]
fn hot_rejects_altered_transaction_after_signing() {
    let tx = Tx { mutate_output_after_signing: true, ..seq(1000) };
    reject("Left(@SIG1)", tx);
}

// ---------- cold path: signature by B, no time check ----------

#[test]
fn cold_accepts_default_sequence() {
    accept("Right(@SIG2)", Tx::default());
}

#[test]
fn cold_accepts_zero_and_small_distances_without_time_check() {
    accept("Right(@SIG2)", seq(0));
    accept("Right(@SIG2)", seq(1));
    accept("Right(@SIG2)", seq(999));
}

#[test]
fn cold_accepts_time_based_and_disabled_sequences() {
    accept("Right(@SIG2)", seq(0x0040_0001));
    accept("Right(@SIG2)", seq(0x8000_0000));
}

#[test]
fn cold_accepts_version_1() {
    accept("Right(@SIG2)", Tx { version: 1, sequence: 0, ..Tx::default() });
}

#[test]
fn cold_accepts_with_other_inputs() {
    let tx = Tx { sequence: 0, other_sequence: Some(0x0040_ffff), ..Tx::default() };
    accept("Right(@SIG2)", tx);
}

#[test]
fn cold_rejects_invalid_signature() {
    reject("Right(@INVALID)", Tx::default());
}

#[test]
fn cold_rejects_hot_key_signature() {
    reject("Right(@SIG1)", Tx::default());
}

#[test]
fn cold_rejects_altered_transaction_after_signing() {
    let tx = Tx { mutate_output_after_signing: true, ..Tx::default() };
    reject("Right(@SIG2)", tx);
}
