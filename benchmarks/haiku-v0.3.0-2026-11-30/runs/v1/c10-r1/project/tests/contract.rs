mod common;
use common::{evaluate, Failure, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// A 32-byte big-endian witness whose value is `last` (all other bytes zero).
fn word(last: u8) -> String {
    format!("0x{}{:02x}", "00".repeat(31), last)
}

fn run(a: &str, b: &str) -> Result<(), Failure> {
    evaluate(SOURCE, &[], &[("A", a), ("B", b)], Tx::default())
}

fn assert_execution_rejects(result: Result<(), Failure>) {
    let error = result.expect_err("spend was accepted but must be rejected");
    assert_eq!(error.stage, "execution", "unexpected failure stage: {error:?}");
}

#[test]
fn rejects_identical_witnesses() {
    // Digests trivially match, but the values are equal, so the distinctness check must fail.
    let a = word(1);
    assert_execution_rejects(run(&a, &a));
}

#[test]
fn rejects_identical_zero_witnesses() {
    let a = word(0);
    assert_execution_rejects(run(&a, &a));
}

#[test]
fn rejects_distinct_witnesses_with_different_digests() {
    // Distinct values whose SHA-256 digests differ (no collision): must reject.
    let a = word(1);
    let b = word(2);
    assert_execution_rejects(run(&a, &b));
}

#[test]
fn rejects_values_differing_in_last_byte_only() {
    let a = word(0);
    let b = word(1);
    assert_execution_rejects(run(&a, &b));
}

#[test]
fn rejects_witness_b_differing_only_in_first_byte() {
    let a = word(7);
    let b = format!("0x01{}07", "00".repeat(30));
    assert_ne!(a, b);
    assert_execution_rejects(run(&a, &b));
}

#[test]
fn rejects_missing_witness_b() {
    let a = word(1);
    let error = evaluate(SOURCE, &[], &[("A", &a)], Tx::default())
        .expect_err("spend with missing witness must fail");
    assert_eq!(error.stage, "satisfaction", "unexpected failure stage: {error:?}");
}

#[test]
fn rejects_short_witness() {
    // 31 bytes is not a valid u256 witness.
    let a = word(1);
    let short = format!("0x{}", "00".repeat(31));
    let error = run(&a, &short).expect_err("31-byte witness must fail");
    assert_eq!(error.stage, "witness-parsing", "unexpected failure stage: {error:?}");
}

#[test]
fn rejects_long_witness() {
    // 33 bytes is not a valid u256 witness.
    let a = word(1);
    let long = format!("0x{}", "00".repeat(33));
    let error = run(&a, &long).expect_err("33-byte witness must fail");
    assert_eq!(error.stage, "witness-parsing", "unexpected failure stage: {error:?}");
}

#[test]
fn source_compiles_through_fixture() {
    // Fixture compilation stage must succeed; a rejection here is an execution failure, not compile failure.
    let a = word(1);
    let error = run(&a, &a).expect_err("identical witnesses must be rejected");
    assert_ne!(error.stage, "compilation", "contract failed to compile: {error:?}");
}
