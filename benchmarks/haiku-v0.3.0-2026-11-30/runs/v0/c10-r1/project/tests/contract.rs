mod common;
use common::{evaluate, pubkey_hash, Tx};
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::{Arguments, CompiledProgram};

const SOURCE: &str = include_str!("../simf/contract.simf");

const ZERO: &str = "0x0000000000000000000000000000000000000000000000000000000000000000";
const ONE: &str = "0x0000000000000000000000000000000000000000000000000000000000000001";
const TWO: &str = "0x0000000000000000000000000000000000000000000000000000000000000002";

/// Active: the source compiles to a Simplicity program with the Elements jet set.
#[test]
fn source_compiles_with_elements_jets() {
    CompiledProgram::new(
        SOURCE,
        Arguments::default(),
        false,
        Box::new(ElementsJetHinter),
    )
    .unwrap_or_else(|error| panic!("{error}"));
}

/// Active: the fixture's pubkey hashes are the SHA256 of the 32-byte x-only keys, and
/// distinct keys have distinct hashes. Used by the negative cases below.
#[test]
fn fixture_key_hashes_are_distinct() {
    assert_ne!(pubkey_hash(1), pubkey_hash(2));
    assert_ne!(pubkey_hash(1), pubkey_hash(3));
}

// The cases below need the spend to reach execution. The fixture currently stops at
// satisfaction (see the LIMITATION note in tests/common/mod.rs), so they are ignored
// and do NOT count as validation. Run them with `--ignored` once the fixture is fixed.

fn assert_execution_rejected(witnesses: &[(&str, &str)]) {
    let error = evaluate(SOURCE, &[], witnesses, Tx::default())
        .expect_err("expected the spend to be rejected");
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
#[ignore = "fixture cannot construct WitnessValues in simplex 0.3.0"]
fn rejects_identical_witnesses() {
    assert_execution_rejected(&[("A", ONE), ("B", ONE)]);
}

#[test]
#[ignore = "fixture cannot construct WitnessValues in simplex 0.3.0"]
fn rejects_identical_zero_witnesses() {
    assert_execution_rejected(&[("A", ZERO), ("B", ZERO)]);
}

#[test]
#[ignore = "fixture cannot construct WitnessValues in simplex 0.3.0"]
fn rejects_distinct_witnesses_with_different_digests() {
    assert_execution_rejected(&[("A", "@PK1"), ("B", "@PK2")]);
}

#[test]
#[ignore = "fixture cannot construct WitnessValues in simplex 0.3.0"]
fn rejects_distinct_small_values_with_different_digests() {
    assert_execution_rejected(&[("A", ZERO), ("B", ONE)]);
    assert_execution_rejected(&[("A", ONE), ("B", TWO)]);
}

#[test]
#[ignore = "fixture cannot construct WitnessValues in simplex 0.3.0"]
fn rejects_wrong_length_witness() {
    let short = format!("0x{}01", "00".repeat(30));
    assert_eq!(short.len(), 2 + 62);
    let error = evaluate(SOURCE, &[], &[("A", short.as_str()), ("B", TWO)], Tx::default())
        .expect_err("31-byte witness must be rejected");
    assert_eq!(error.stage, "witness-parsing", "{error:?}");
}
