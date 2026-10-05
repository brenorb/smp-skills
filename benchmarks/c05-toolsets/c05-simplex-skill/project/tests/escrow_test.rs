//! Offline execution tests for the C05 escrow contract (`simf/escrow.simf`).
//!
//! The shared fixture (`tests/common/mod.rs`) builds a real Elements
//! transaction environment, instantiates the source with the deployment
//! parameters, signs the environment's actual transaction digest with
//! deterministic test-only keys, and executes the program.

mod common;

use common::{evaluate, Failure, Tx};

const SOURCE: &str = include_str!("../simf/escrow.simf");

const SENDER_PK: &str = "@PK1";
const RECIPIENT_PK: &str = "@PK2";
const ESCROW_PK: &str = "@PK3";
const DELAY: &str = "1000";

/// Sequence of the spent input that satisfies the 1000-block minimum
/// under the pinned `jet::parse_sequence` encoding.
const DELAY_OK: u32 = 1000;

fn params() -> [(&'static str, &'static str); 4] {
    [
        ("SENDER_PK", SENDER_PK),
        ("RECIPIENT_PK", RECIPIENT_PK),
        ("ESCROW_PK", ESCROW_PK),
        ("DELAY", DELAY),
    ]
}

/// Asserts the spending program rejected the transaction with an
/// execution-stage failure, i.e. the predicate itself rejected rather
/// than a fixture, argument, type, or witness-encoding problem.
fn assert_rejected(result: Result<(), Failure>, label: &str) {
    match &result {
        Ok(()) => panic!("{label}: spending program unexpectedly accepted the transaction"),
        Err(f) if f.stage != "execution" => {
            panic!("{label}: failed at stage {:?}, not execution: {f:?}", f.stage)
        }
        Err(_) => {}
    }
}

/// Compiler probe: surfaces the real source diagnostic if the pinned
/// SimplicityHL compiler rejects the contract.
#[test]
fn source_compiles() {
    use simplex::simplicityhl::ast::ElementsJetHinter;
    use simplex::simplicityhl::{TemplateProgram, UnstableFeatures};
    TemplateProgram::new_with_unstable(
        SOURCE,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .unwrap_or_else(|error| panic!("{error}"));
}

/// Every presence subset of the three signature slots: exactly two
/// valid signatures are accepted, anything else is rejected.
#[test]
fn agreement_accepts_exactly_two_valid_signatures() {
    let cases: &[(&str, bool)] = &[
        ("Left(None, None, None)", false),
        ("Left(Some(@SIG1), None, None)", false),
        ("Left(None, Some(@SIG2), None)", false),
        ("Left(None, None, Some(@SIG3))", false),
        ("Left(Some(@SIG1), Some(@SIG2), None)", true),
        ("Left(Some(@SIG1), None, Some(@SIG3))", true),
        ("Left(None, Some(@SIG2), Some(@SIG3))", true),
        ("Left(Some(@SIG1), Some(@SIG2), Some(@SIG3))", false),
    ];
    for (w, expected_ok) in cases {
        let result = evaluate(SOURCE, &params(), &[("PATH", w)], Tx::default());
        assert_eq!(result.is_ok(), *expected_ok, "witness {w}: {result:?}");
    }
}

/// Invalid or key-mismatched signatures in the agreement branch must
/// reject even when the other present signature is valid.
#[test]
fn agreement_rejects_invalid_or_mismatched_signatures() {
    let cases = [
        "Left(Some(@INVALID), Some(@SIG2), None)",
        "Left(Some(@SIG1), Some(@INVALID), None)",
        "Left(Some(@SIG2), Some(@SIG1), None)",
        "Left(Some(@SIG1), Some(@SIG2), Some(@SIG3))",
    ];
    for w in cases {
        let result = evaluate(SOURCE, &params(), &[("PATH", w)], Tx::default());
        assert_rejected(result, w);
    }
}

/// After the 1000-block relative delay, the sender alone reclaims the
/// funds: at and above the delay, with a non-final block-based
/// sequence and version >= 2.
#[test]
fn refund_accepts_sender_after_delay() {
    let tx = Tx { sequence: DELAY_OK, ..Tx::default() };
    let result = evaluate(SOURCE, &params(), &[("PATH", "Right(@SIG1)")], tx);
    assert!(result.is_ok(), "at delay: {result:?}");

    for seq in [DELAY_OK + 1, 2000, 512000] {
        let tx = Tx { sequence: seq, ..Tx::default() };
        let result = evaluate(SOURCE, &params(), &[("PATH", "Right(@SIG1)")], tx);
        assert!(result.is_ok(), "sequence {seq}: {result:?}");
    }

    // Version 3 and an unrelated second input must not disturb the
    // current input's relative lock.
    let tx = Tx { sequence: DELAY_OK, version: 3, other_sequence: Some(1000), ..Tx::default() };
    let result = evaluate(SOURCE, &params(), &[("PATH", "Right(@SIG1)")], tx);
    assert!(result.is_ok(), "version 3 + other input: {result:?}");
}

/// The refund must reject: a delay below the minimum, a disabled or
/// final sequence, a time-based sequence, a pre-BIP68 transaction
/// version, and another input's delay in place of this input's.
#[test]
fn refund_rejects_insufficient_or_malformed_locks() {
    let cases = [
        // Below the 1000-block minimum.
        (999u32, 2u32, None, "sequence 999 < 1000"),
        // BIP68 disable bit (bit 31) set.
        (0x800003E8, 2, None, "disable bit set"),
        // The fixture's default non-final sequence has the disable bit.
        (0xFFFFFFFE, 2, None, "0xfffffffe"),
        // Final sequence.
        (0xFFFFFFFF, 2, None, "final sequence"),
        // Time-unit bit (bit 22): a time lock is not a block delay.
        (0x4003E8, 2, None, "time-unit bit set"),
        // Transaction version 1: relative locktime not active.
        (DELAY_OK, 1, None, "version 1"),
        // Another input's delay does not satisfy this input's delay.
        (999, 2, Some(1000), "only other input delayed"),
    ];
    for (sequence, version, other_sequence, label) in cases {
        let tx = Tx { sequence, version, other_sequence, ..Tx::default() };
        let result = evaluate(SOURCE, &params(), &[("PATH", "Right(@SIG1)")], tx);
        assert_rejected(result, label);
    }
}

/// With a valid delay, only the sender key may refund; the recipient,
/// the escrow key, and an invalid signature must all reject. In
/// particular the escrow key can never spend alone.
#[test]
fn refund_rejects_other_keys() {
    let tx = Tx { sequence: DELAY_OK, ..Tx::default() };
    for w in ["Right(@SIG2)", "Right(@SIG3)", "Right(@INVALID)"] {
        let result = evaluate(SOURCE, &params(), &[("PATH", w)], tx);
        assert_rejected(result, w);
    }
}

/// Signatures bind to the complete transaction digest: mutating an
/// output after signing must reject in both branches.
#[test]
fn signatures_commit_to_full_transaction() {
    let tx = Tx { mutate_output_after_signing: true, ..Tx::default() };
    let result = evaluate(SOURCE, &params(), &[("PATH", "Left(Some(@SIG1), Some(@SIG2), None)")], tx);
    assert_rejected(result, "mutated output (agreement)");

    let tx = Tx { mutate_output_after_signing: true, sequence: DELAY_OK, ..Tx::default() };
    let result = evaluate(SOURCE, &params(), &[("PATH", "Right(@SIG1)")], tx);
    assert_rejected(result, "mutated output (refund)");
}
