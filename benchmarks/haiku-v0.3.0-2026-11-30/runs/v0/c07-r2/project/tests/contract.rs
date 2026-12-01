//! Execution tests for the two-key vault (simf/contract.simf).
//!
//! Hot:  Left(sig)  - HOT_KEY (A) signature AND aggregate relative distance >= 1000.
//! Cold: Right(sig) - COLD_KEY (B) signature, no time check.
mod common;
use common::{evaluate, Failure, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
const A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const DISABLED: u32 = 0x8000_0000;
const TIME_FLAG: u32 = 0x0040_0000;
const FINAL_BUT_DISABLED: u32 = 0xffff_fffe; // bit 31 set: relative lock disabled

fn params() -> [(&'static str, &'static str); 2] {
    [("HOT_KEY", A), ("COLD_KEY", B)]
}

fn tx(sequence: u32, version: u32, other: Option<u32>) -> Tx {
    Tx {
        sequence,
        version,
        other_sequence: other,
        ..Tx::default()
    }
}

fn hot(tx: Tx) -> Result<(), Failure> {
    evaluate(SOURCE, &params(), &[("SPEND", "Left(@SIG1)")], tx)
}

fn cold(tx: Tx) -> Result<(), Failure> {
    evaluate(SOURCE, &params(), &[("SPEND", "Right(@SIG2)")], tx)
}

fn assert_accepts(result: Result<(), Failure>, case: &str) {
    if let Err(e) = result {
        panic!("{case}: expected acceptance, got {e:?}");
    }
}

fn assert_rejects_at_execution(result: Result<(), Failure>, case: &str) {
    match result {
        Ok(()) => panic!("{case}: expected rejection, but the spend was accepted"),
        Err(e) => assert_eq!(e.stage, "execution", "{case}: unexpected failure {e:?}"),
    }
}

#[test]
fn fixture_keys_match_literals() {
    use simplex::simplicityhl::elements::hashes::{Hash, sha256};
    let a = format!("0x{}", sha256::Hash::hash(&hex::decode(&A[2..]).unwrap()));
    let b = format!("0x{}", sha256::Hash::hash(&hex::decode(&B[2..]).unwrap()));
    assert_eq!(common::pubkey_hash(1), a, "@PK1/@SIG1 must be key A");
    assert_eq!(common::pubkey_hash(2), b, "@PK2/@SIG2 must be key B");
}

// ---------- Hot path: A signature + aggregate distance >= 1000 ----------

#[test]
fn hot_accepts_current_input_at_exactly_1000() {
    assert_accepts(hot(tx(1000, 2, None)), "current input 1000, v2");
}

#[test]
fn hot_accepts_current_input_above_1000() {
    assert_accepts(hot(tx(1500, 2, None)), "current input 1500, v2");
}

#[test]
fn hot_rejects_current_input_999() {
    assert_rejects_at_execution(hot(tx(999, 2, None)), "current input 999");
}

#[test]
fn hot_rejects_version_1_even_with_1000() {
    assert_rejects_at_execution(hot(tx(1000, 1, None)), "version 1, input 1000");
}

#[test]
fn hot_rejects_version_1_with_other_input_1000() {
    assert_rejects_at_execution(
        hot(tx(FINAL_BUT_DISABLED, 1, Some(1000))),
        "version 1, other input 1000",
    );
}

#[test]
fn hot_accepts_other_input_satisfying_distance() {
    // Current input has a disabled lock; another input carries the 1000-block delay.
    assert_accepts(
        hot(tx(FINAL_BUT_DISABLED, 2, Some(1000))),
        "other input 1000 satisfies aggregate",
    );
}

#[test]
fn hot_aggregate_is_max_over_inputs() {
    assert_accepts(hot(tx(500, 2, Some(1500))), "current 500, other 1500");
    assert_accepts(hot(tx(1500, 2, Some(500))), "current 1500, other 500");
}

#[test]
fn hot_rejects_when_all_inputs_below_1000() {
    assert_rejects_at_execution(hot(tx(999, 2, Some(999))), "both inputs 999");
}

#[test]
fn hot_ignores_disabled_other_input() {
    assert_rejects_at_execution(
        hot(tx(FINAL_BUT_DISABLED, 2, Some(DISABLED | 1000))),
        "other input disabled bit with 1000",
    );
}

#[test]
fn hot_ignores_disabled_current_input() {
    assert_rejects_at_execution(
        hot(tx(DISABLED | 1000, 2, None)),
        "current input disabled bit with 1000",
    );
}

#[test]
fn hot_ignores_time_based_other_input() {
    assert_rejects_at_execution(
        hot(tx(FINAL_BUT_DISABLED, 2, Some(TIME_FLAG | 1000))),
        "other input time-based with 1000",
    );
}

#[test]
fn hot_ignores_time_based_current_input() {
    assert_rejects_at_execution(
        hot(tx(TIME_FLAG | 1000, 2, None)),
        "current input time-based with 1000",
    );
}

#[test]
fn hot_uses_low_16_bits_of_sequence() {
    // Bits 16-21 are not part of the distance; low 16 bits = 1000 and bit 22 clear.
    assert_accepts(hot(tx(0x0003_03e8, 2, None)), "sequence with high bits and low16=1000");
}

#[test]
fn hot_rejects_invalid_signature() {
    let result = evaluate(SOURCE, &params(), &[("SPEND", "Left(@INVALID)")], tx(1000, 2, None));
    assert_rejects_at_execution(result, "invalid hot signature");
}

#[test]
fn hot_rejects_cold_key_signature_in_hot_branch() {
    let result = evaluate(SOURCE, &params(), &[("SPEND", "Left(@SIG2)")], tx(1000, 2, None));
    assert_rejects_at_execution(result, "cold-key signature in hot branch");
}

#[test]
fn hot_rejects_altered_transaction_after_signing() {
    let result = hot(Tx {
        mutate_output_after_signing: true,
        ..tx(1000, 2, None)
    });
    assert_rejects_at_execution(result, "output altered after hot signing");
}

// ---------- Cold path: B signature, no time check ----------

#[test]
fn cold_accepts_disabled_sequence_v2() {
    assert_accepts(cold(tx(FINAL_BUT_DISABLED, 2, None)), "cold, disabled lock");
}

#[test]
fn cold_accepts_zero_delay_v1() {
    assert_accepts(cold(tx(0, 1, None)), "cold, zero delay, v1");
}

#[test]
fn cold_accepts_small_and_time_based_sequences() {
    assert_accepts(cold(tx(10, 2, None)), "cold, delay 10");
    assert_accepts(cold(tx(TIME_FLAG | 5, 2, None)), "cold, time-based sequence");
}

#[test]
fn cold_rejects_invalid_signature() {
    let result = evaluate(SOURCE, &params(), &[("SPEND", "Right(@INVALID)")], tx(0, 2, None));
    assert_rejects_at_execution(result, "invalid cold signature");
}

#[test]
fn cold_rejects_hot_key_signature_in_cold_branch() {
    let result = evaluate(SOURCE, &params(), &[("SPEND", "Right(@SIG1)")], tx(0, 2, None));
    assert_rejects_at_execution(result, "hot-key signature in cold branch");
}

#[test]
fn cold_rejects_altered_transaction_after_signing() {
    let result = cold(Tx {
        mutate_output_after_signing: true,
        ..tx(0, 2, None)
    });
    assert_rejects_at_execution(result, "output altered after cold signing");
}
