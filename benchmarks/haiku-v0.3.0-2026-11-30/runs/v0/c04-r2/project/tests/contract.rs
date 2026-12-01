mod common;
use common::{evaluate, Failure, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Sender A and recipient B (sample literals). Fixture keys @PK1 / @SIG1 use secret 1 (= A)
// and @PK2 / @SIG2 use secret 2 (= B); the positive tests below only pass if these match.
const SENDER: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const RECIPIENT: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

/// `recipient` = None omits the recipient witness (recovery); Some(sig) selects cooperation.
fn spend(sender_sig: &str, recipient: Option<&str>, tx: Tx) -> Result<(), Failure> {
    let recipient_text = match recipient {
        Some(sig) => format!("Some({sig})"),
        None => "None".to_string(),
    };
    evaluate(
        SOURCE,
        &[("SENDER", SENDER), ("RECIPIENT", RECIPIENT)],
        &[("SENDER_SIG", sender_sig), ("RECIPIENT_SIG", recipient_text.as_str())],
        tx,
    )
}

fn accept(result: Result<(), Failure>) {
    assert!(result.is_ok(), "expected acceptance, got {result:?}");
}

fn reject_in_execution(result: Result<(), Failure>) {
    let error = result.expect_err("expected rejection, but the spend was accepted");
    assert_eq!(error.stage, "execution", "unexpected failure stage: {error:?}");
}

fn locktime(height: u32) -> Tx {
    Tx { locktime: height, ..Tx::default() }
}

// ---------- Cooperation: recipient signature supplied ----------

#[test]
fn coop_accepts_both_signatures_zero_locktime() {
    accept(spend("@SIG1", Some("@SIG2"), Tx::default()));
}

#[test]
fn coop_accepts_below_recovery_height() {
    accept(spend("@SIG1", Some("@SIG2"), locktime(999)));
}

#[test]
fn coop_accepts_at_and_above_recovery_height() {
    accept(spend("@SIG1", Some("@SIG2"), locktime(1000)));
    accept(spend("@SIG1", Some("@SIG2"), locktime(400_000_000)));
}

#[test]
fn coop_accepts_time_locktime_and_final_sequence() {
    accept(spend("@SIG1", Some("@SIG2"), locktime(500_000_000)));
    let final_seq = Tx { sequence: 0xffff_ffff, ..Tx::default() };
    accept(spend("@SIG1", Some("@SIG2"), final_seq));
}

#[test]
fn coop_rejects_invalid_recipient_signature() {
    reject_in_execution(spend("@SIG1", Some("@INVALID"), Tx::default()));
}

#[test]
fn coop_rejects_invalid_sender_signature() {
    reject_in_execution(spend("@INVALID", Some("@SIG2"), Tx::default()));
}

#[test]
fn coop_rejects_sender_signature_by_wrong_key() {
    reject_in_execution(spend("@SIG2", Some("@SIG2"), Tx::default()));
    reject_in_execution(spend("@SIG3", Some("@SIG2"), Tx::default()));
}

#[test]
fn coop_rejects_recipient_signature_by_wrong_key() {
    reject_in_execution(spend("@SIG1", Some("@SIG1"), Tx::default()));
    reject_in_execution(spend("@SIG1", Some("@SIG3"), Tx::default()));
}

#[test]
fn coop_rejects_altered_transaction_after_signing() {
    let tx = Tx { mutate_output_after_signing: true, ..Tx::default() };
    reject_in_execution(spend("@SIG1", Some("@SIG2"), tx));
}

// ---------- Recovery: recipient witness omitted ----------

#[test]
fn recovery_accepts_at_and_above_height_1000() {
    accept(spend("@SIG1", None, locktime(1000)));
    accept(spend("@SIG1", None, locktime(1001)));
    accept(spend("@SIG1", None, locktime(499_999_999)));
}

#[test]
fn recovery_rejects_below_height_1000() {
    reject_in_execution(spend("@SIG1", None, locktime(999)));
    reject_in_execution(spend("@SIG1", None, locktime(0)));
}

#[test]
fn recovery_rejects_final_sequence_even_with_high_locktime() {
    // All inputs final => effective lock height is zero.
    let tx = Tx { locktime: 1000, sequence: 0xffff_ffff, ..Tx::default() };
    reject_in_execution(spend("@SIG1", None, tx));
}

#[test]
fn recovery_accepts_when_another_input_is_nonfinal() {
    // Current input final, another input nonfinal => effective lock height is 1000.
    let tx = Tx {
        locktime: 1000,
        sequence: 0xffff_ffff,
        other_sequence: Some(0xffff_fffe),
        ..Tx::default()
    };
    accept(spend("@SIG1", None, tx));
}

#[test]
fn recovery_rejects_time_based_locktime() {
    // Raw locktime >= 500000000 is a time lock; effective height is zero.
    reject_in_execution(spend("@SIG1", None, locktime(500_000_000)));
}

#[test]
fn recovery_rejects_invalid_sender_signature() {
    reject_in_execution(spend("@INVALID", None, locktime(1000)));
}

#[test]
fn recovery_rejects_sender_signature_by_wrong_key() {
    reject_in_execution(spend("@SIG2", None, locktime(1000)));
    reject_in_execution(spend("@SIG3", None, locktime(1000)));
}

#[test]
fn recovery_rejects_altered_transaction_after_signing() {
    let tx = Tx { locktime: 1000, mutate_output_after_signing: true, ..Tx::default() };
    reject_in_execution(spend("@SIG1", None, tx));
}

#[test]
fn recovery_rejects_missing_sender_signature() {
    // Only the recipient witness is supplied; the sender witness is required.
    let error = evaluate(
        SOURCE,
        &[("SENDER", SENDER), ("RECIPIENT", RECIPIENT)],
        &[("RECIPIENT_SIG", "None")],
        locktime(1000),
    )
    .expect_err("missing sender witness must not satisfy the program");
    assert_eq!(error.stage, "satisfaction", "unexpected failure: {error:?}");
}
