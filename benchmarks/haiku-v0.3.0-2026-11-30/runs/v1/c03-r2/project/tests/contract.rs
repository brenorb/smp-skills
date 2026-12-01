//! Execution tests for the 2-of-3 fixed-key account in `simf/contract.simf`.
//!
//! Keys: slot A = 79be...1798 (secret 1, fixture `@PK1`/`@SIG1`),
//!       slot B = c604...9ee5 (secret 2, fixture `@PK2`/`@SIG2`),
//!       slot C = f930...36f9 (secret 3, fixture `@PK3`/`@SIG3`).
//! These fixture secrets produce exactly the A, B, C x-only keys of the request.
mod common;
use common::{Tx, evaluate};

const SOURCE: &str = include_str!("../simf/contract.simf");

const ABSENT: &str = "None";
const SIG_A: &str = "Some(@SIG1)";
const SIG_B: &str = "Some(@SIG2)";
const SIG_C: &str = "Some(@SIG3)";
const INVALID: &str = "Some(@INVALID)";

fn run(a: &str, b: &str, c: &str) -> Result<(), common::Failure> {
    evaluate(
        SOURCE,
        &[],
        &[("SIG_A", a), ("SIG_B", b), ("SIG_C", c)],
        Tx::default(),
    )
}

fn assert_accepts(a: &str, b: &str, c: &str) {
    if let Err(e) = run(a, b, c) {
        panic!("expected acceptance for ({a}, {b}, {c}): {e:?}");
    }
}

fn assert_rejects(a: &str, b: &str, c: &str) {
    match run(a, b, c) {
        Ok(()) => panic!("expected rejection for ({a}, {b}, {c}) but it was accepted"),
        Err(e) => assert_eq!(
            e.stage, "execution",
            "expected an execution-stage rejection for ({a}, {b}, {c}): {e:?}"
        ),
    }
}

#[test]
fn accepts_each_valid_pair() {
    assert_accepts(SIG_A, SIG_B, ABSENT); // A + B
    assert_accepts(SIG_A, ABSENT, SIG_C); // A + C
    assert_accepts(ABSENT, SIG_B, SIG_C); // B + C
}

#[test]
fn rejects_zero_signatures() {
    assert_rejects(ABSENT, ABSENT, ABSENT);
}

#[test]
fn rejects_single_valid_signature() {
    assert_rejects(SIG_A, ABSENT, ABSENT);
    assert_rejects(ABSENT, SIG_B, ABSENT);
    assert_rejects(ABSENT, ABSENT, SIG_C);
}

#[test]
fn rejects_three_valid_signatures() {
    assert_rejects(SIG_A, SIG_B, SIG_C);
}

#[test]
fn rejects_two_valid_plus_invalid_third() {
    // Each present slot gets an invalid signature in turn while the other two are valid.
    assert_rejects(SIG_A, SIG_B, INVALID);
    assert_rejects(SIG_A, INVALID, SIG_C);
    assert_rejects(INVALID, SIG_B, SIG_C);
}

#[test]
fn rejects_two_present_with_one_invalid() {
    assert_rejects(SIG_A, INVALID, ABSENT);
    assert_rejects(INVALID, ABSENT, SIG_C);
    assert_rejects(ABSENT, INVALID, SIG_C);
}

#[test]
fn rejects_signature_from_wrong_key() {
    // A valid BIP340 signature by key B placed in slot A (and vice versa).
    assert_rejects("Some(@SIG2)", ABSENT, SIG_C);
    assert_rejects(SIG_A, "Some(@SIG1)", ABSENT);
    assert_rejects(ABSENT, "Some(@SIG3)", SIG_C);
}

#[test]
fn rejects_valid_pair_when_transaction_altered_after_signing() {
    let tx = Tx {
        mutate_output_after_signing: true,
        ..Tx::default()
    };
    let result = evaluate(
        SOURCE,
        &[],
        &[("SIG_A", SIG_A), ("SIG_B", SIG_B), ("SIG_C", ABSENT)],
        tx,
    );
    let error = result.expect_err("signatures over a different transaction must reject");
    assert_eq!(error.stage, "execution", "{error:?}");
}

#[test]
fn rejects_missing_witness_slot() {
    // SIG_C not supplied at all: witness satisfaction must fail, so the spend is refused.
    let result = evaluate(
        SOURCE,
        &[],
        &[("SIG_A", SIG_A), ("SIG_B", SIG_B)],
        Tx::default(),
    );
    assert!(result.is_err(), "missing witness must not produce a valid spend");
}

#[test]
fn exhaustive_slot_states() {
    // Each slot is absent, a valid signature by its own key, or an invalid signature.
    // Expected: accept iff exactly two slots are present and none is invalid.
    let valid = ["@SIG1", "@SIG2", "@SIG3"];
    let mut accepted = 0;
    for code in 0..27u32 {
        let mut rest = code;
        let mut texts: Vec<String> = Vec::new();
        let mut present = 0;
        let mut any_invalid = false;
        for &sig in &valid {
            match rest % 3 {
                0 => texts.push("None".to_string()),
                1 => {
                    texts.push(format!("Some({sig})"));
                    present += 1;
                }
                _ => {
                    texts.push("Some(@INVALID)".to_string());
                    present += 1;
                    any_invalid = true;
                }
            }
            rest /= 3;
        }
        let expect_ok = present == 2 && !any_invalid;
        let witnesses = [
            ("SIG_A", texts[0].as_str()),
            ("SIG_B", texts[1].as_str()),
            ("SIG_C", texts[2].as_str()),
        ];
        let result = evaluate(SOURCE, &[], &witnesses, Tx::default());
        if expect_ok {
            accepted += 1;
            assert!(result.is_ok(), "expected accept for {texts:?}: {result:?}");
        } else {
            let error = result.expect_err(&format!("expected reject for {texts:?}"));
            assert_eq!(error.stage, "execution", "{texts:?}: {error:?}");
        }
    }
    // Exactly the 3 pair choices times 1 valid assignment each = 3 accepting combinations.
    assert_eq!(accepted, 3);
}
