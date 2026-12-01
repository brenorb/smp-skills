//! Acceptance/rejection execution tests for simf/contract.simf.
//!
//! Deployment parameters: SENDER = A, RECIPIENT = B (fixed literals).
//! Witnesses: SENDER_SIG (always required), RECIPIENT_SIG (Some = cooperation, None = recovery).
//!
//! Fixture keys: secret 1 => A, secret 2 => B (verified by the acceptance tests below,
//! since a BIP340 signature only verifies under the key that produced it).

mod common;
use common::{Failure, Tx, evaluate};

const SOURCE: &str = include_str!("../simf/contract.simf");

const A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

fn run(sender_sig: &str, recipient_sig: &str, tx: Tx) -> Result<(), Failure> {
    evaluate(
        SOURCE,
        &[("SENDER", A), ("RECIPIENT", B)],
        &[("SENDER_SIG", sender_sig), ("RECIPIENT_SIG", recipient_sig)],
        tx,
    )
}

fn accept(result: Result<(), Failure>) {
    if let Err(e) = result {
        panic!("expected acceptance, got {e:?}");
    }
}

fn reject(result: Result<(), Failure>) {
    match result {
        Ok(()) => panic!("expected rejection, but the program accepted"),
        Err(e) => assert_eq!(e.stage, "execution", "rejected at wrong stage: {e:?}"),
    }
}

fn height(locktime: u32) -> Tx {
    Tx { locktime, ..Tx::default() }
}

fn final_sequence(locktime: u32) -> Tx {
    Tx { locktime, sequence: 0xffff_ffff, ..Tx::default() }
}

// ---- Fixture key identity -------------------------------------------------

#[test]
fn literal_a_is_fixture_key_1_and_b_is_key_2() {
    accept(run("@SIG1", "None", height(1000)));
    accept(run("@SIG1", "Some(@SIG2)", Tx::default()));
    reject(run("@SIG2", "None", height(1000)));
    reject(run("@SIG1", "Some(@SIG1)", Tx::default()));
}

// ---- Cooperation: Some(recipient_sig), no time restriction ----------------

#[test]
fn coop_both_signatures_accepted() {
    accept(run("@SIG1", "Some(@SIG2)", Tx::default()));
}

#[test]
fn coop_accepted_with_zero_locktime_and_final_sequence() {
    accept(run("@SIG1", "Some(@SIG2)", final_sequence(0)));
}

#[test]
fn coop_accepted_below_height_threshold() {
    accept(run("@SIG1", "Some(@SIG2)", height(999)));
}

#[test]
fn coop_accepted_with_timestamp_locktime() {
    accept(run("@SIG1", "Some(@SIG2)", height(600_000_000)));
}

#[test]
fn coop_recipient_signature_invalid_rejected() {
    reject(run("@SIG1", "Some(@INVALID)", Tx::default()));
}

#[test]
fn coop_recipient_signature_from_third_key_rejected() {
    reject(run("@SIG1", "Some(@SIG3)", Tx::default()));
}

#[test]
fn coop_recipient_signature_from_sender_key_rejected() {
    reject(run("@SIG1", "Some(@SIG1)", Tx::default()));
}

#[test]
fn coop_sender_signature_invalid_rejected() {
    reject(run("@INVALID", "Some(@SIG2)", Tx::default()));
}

#[test]
fn coop_sender_signature_from_recipient_key_rejected() {
    reject(run("@SIG2", "Some(@SIG2)", Tx::default()));
}

#[test]
fn coop_altered_transaction_rejected() {
    reject(run(
        "@SIG1",
        "Some(@SIG2)",
        Tx { mutate_output_after_signing: true, ..Tx::default() },
    ));
}

// ---- Recovery: None, sender signature + effective height >= 1000 ----------

#[test]
fn recovery_at_threshold_accepted() {
    accept(run("@SIG1", "None", height(1000)));
}

#[test]
fn recovery_above_threshold_accepted() {
    accept(run("@SIG1", "None", height(1001)));
    accept(run("@SIG1", "None", height(499_999_999)));
}

#[test]
fn recovery_below_threshold_rejected() {
    reject(run("@SIG1", "None", height(999)));
}

#[test]
fn recovery_zero_locktime_rejected() {
    reject(run("@SIG1", "None", height(0)));
}

#[test]
fn recovery_final_sequence_disables_lock_rejected() {
    // Raw locktime 1000 but all inputs final => effective lock height 0.
    reject(run("@SIG1", "None", final_sequence(1000)));
}

#[test]
fn recovery_timestamp_locktime_is_not_a_height_rejected() {
    // Raw locktime >= 500000000 is a time lock => effective height 0.
    reject(run("@SIG1", "None", height(500_000_000)));
    reject(run("@SIG1", "None", height(600_000_000)));
}

#[test]
fn recovery_invalid_sender_signature_rejected() {
    reject(run("@INVALID", "None", height(1000)));
}

#[test]
fn recovery_requires_sender_key_not_recipient_key() {
    reject(run("@SIG2", "None", height(1000)));
}

#[test]
fn recovery_altered_transaction_rejected() {
    reject(run(
        "@SIG1",
        "None",
        Tx { locktime: 1000, mutate_output_after_signing: true, ..Tx::default() },
    ));
}

// ---- Witness presence ------------------------------------------------------

#[test]
fn missing_sender_signature_witness_rejected_at_satisfaction() {
    let result = evaluate(
        SOURCE,
        &[("SENDER", A), ("RECIPIENT", B)],
        &[("RECIPIENT_SIG", "Some(@SIG2)")],
        Tx::default(),
    );
    let e = result.expect_err("missing SENDER_SIG must not accept");
    assert_eq!(e.stage, "satisfaction", "{e:?}");
}

#[test]
fn missing_recipient_witness_rejected_at_satisfaction() {
    // The Option witness must be present; recovery is expressed as the value None.
    let result = evaluate(
        SOURCE,
        &[("SENDER", A), ("RECIPIENT", B)],
        &[("SENDER_SIG", "@SIG1")],
        height(1000),
    );
    let e = result.expect_err("absent RECIPIENT_SIG witness must not accept");
    assert_eq!(e.stage, "satisfaction", "{e:?}");
}
