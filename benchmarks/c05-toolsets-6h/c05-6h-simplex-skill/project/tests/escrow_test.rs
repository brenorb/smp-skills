//! Offline execution tests for the three-party escrow.
//!
//! Fixture keys: @PK1/@SIG1 = sender, @PK2/@SIG2 = recipient, @PK3/@SIG3 =
//! escrow; @INVALID is a zeroed 64-byte signature. Signatures are computed
//! by the fixture over the actual transaction digest of the environment.
//!
//! The agreement witness is `Left((sender_sig, recipient_sig, escrow_sig))`:
//! the pinned SimplicityHL literal parser accepts exactly one value as the
//! payload of a sum constructor, so the signature tuple needs its own
//! parentheses. The refund witness is `Right(sender_sig)`.

mod common;

use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/escrow.simf");

/// Test-only deployment keys; a real deployment uses distinct key pairs.
const PARAMETERS: &[(&str, &str)] = &[
    ("SENDER", "@PK1"),
    ("RECIPIENT", "@PK2"),
    ("ESCROW", "@PK3"),
    ("DELAY", "1000"),
];

fn accept(witness: &str, tx: Tx) {
    let result = evaluate(SOURCE, PARAMETERS, &[("SPEND", witness)], tx);
    assert!(result.is_ok(), "expected spend to succeed, got: {result:?}");
}

fn reject(witness: &str, tx: Tx) {
    let error = evaluate(SOURCE, PARAMETERS, &[("SPEND", witness)], tx)
        .unwrap_err();
    assert_eq!(
        error.stage, "execution",
        "expected an execution-stage policy rejection, got: {error:?}"
    );
}

// ---------- cooperative agreement branch (no delay) ----------

#[test]
fn agreement_sender_recipient() {
    accept("Left((Some(@SIG1), Some(@SIG2), None))", Tx::default());
}

#[test]
fn agreement_sender_escrow() {
    accept("Left((Some(@SIG1), None, Some(@SIG3)))", Tx::default());
}

#[test]
fn agreement_recipient_escrow() {
    accept("Left((None, Some(@SIG2), Some(@SIG3)))", Tx::default());
}

#[test]
fn agreement_all_three_rejected() {
    reject("Left((Some(@SIG1), Some(@SIG2), Some(@SIG3)))", Tx::default());
}

#[test]
fn agreement_sender_alone_rejected() {
    reject("Left((Some(@SIG1), None, None))", Tx::default());
}

#[test]
fn agreement_recipient_alone_rejected() {
    reject("Left((None, Some(@SIG2), None))", Tx::default());
}

#[test]
fn agreement_escrow_alone_rejected() {
    reject("Left((None, None, Some(@SIG3)))", Tx::default());
}

#[test]
fn agreement_no_signatures_rejected() {
    reject("Left((None, None, None))", Tx::default());
}

#[test]
fn agreement_invalid_present_signature_rejected() {
    reject("Left((Some(@SIG1), Some(@INVALID), None))", Tx::default());
}

#[test]
fn agreement_extra_invalid_signature_rejected() {
    reject("Left((Some(@SIG1), Some(@SIG2), Some(@INVALID)))", Tx::default());
}

#[test]
fn agreement_altered_output_rejected() {
    reject(
        "Left((Some(@SIG1), Some(@SIG2), None))",
        Tx { mutate_output_after_signing: true, ..Tx::default() },
    );
}

// ---------- sender refund branch (relative delay 1000 blocks) ----------

#[test]
fn refund_at_exact_delay() {
    accept("Right(@SIG1)", Tx { sequence: 1000, ..Tx::default() });
}

#[test]
fn refund_above_delay() {
    accept("Right(@SIG1)", Tx { sequence: 2000, ..Tx::default() });
}

#[test]
fn refund_below_delay_rejected() {
    reject("Right(@SIG1)", Tx { sequence: 999, ..Tx::default() });
}

#[test]
fn refund_standard_nonfinal_sequence_rejected() {
    // The fixture's default 0xfffffffe encodes a 254-block distance.
    reject("Right(@SIG1)", Tx::default());
}

#[test]
fn refund_time_based_sequence_rejected() {
    reject(
        "Right(@SIG1)",
        Tx { sequence: (1 << 22) | 1000, ..Tx::default() },
    );
}

#[test]
fn refund_disabled_sequence_rejected() {
    reject(
        "Right(@SIG1)",
        Tx { sequence: (1 << 31) | 1000, ..Tx::default() },
    );
}

#[test]
fn refund_final_sequence_rejected() {
    reject(
        "Right(@SIG1)",
        Tx { sequence: 0xffffffff, ..Tx::default() },
    );
}

#[test]
fn refund_version_one_rejected() {
    reject(
        "Right(@SIG1)",
        Tx { sequence: 1000, version: 1, ..Tx::default() },
    );
}

#[test]
fn refund_invalid_signature_rejected() {
    reject("Right(@INVALID)", Tx { sequence: 1000, ..Tx::default() });
}

#[test]
fn refund_recipient_key_rejected() {
    reject("Right(@SIG2)", Tx { sequence: 1000, ..Tx::default() });
}

#[test]
fn refund_other_input_delay_ignored() {
    reject(
        "Right(@SIG1)",
        Tx { sequence: 50, other_sequence: Some(1000), ..Tx::default() },
    );
}

#[test]
fn refund_current_input_delay_holds_with_other_input() {
    accept(
        "Right(@SIG1)",
        Tx { sequence: 1000, other_sequence: Some(50), ..Tx::default() },
    );
}

#[test]
fn refund_altered_output_rejected() {
    reject(
        "Right(@SIG1)",
        Tx {
            sequence: 1000,
            mutate_output_after_signing: true,
            ..Tx::default()
        },
    );
}
