//! C03: 2-of-3 multisig. Any two keys authorize a spend; one key alone
//! cannot. Every supplied signature must verify; exactly two valid
//! signatures are accepted.
mod common;

use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

const PARAMS: [(&str, &str); 4] = [
    ("PK1", "@PK1"),
    ("PK2", "@PK2"),
    ("PK3", "@PK3"),
    ("THRESHOLD", "2"),
];

fn witnesses(w1: &str, w2: &str, w3: &str) -> [(&str, &str); 3] {
    [("SIG1", w1), ("SIG2", w2), ("SIG3", w3)]
}

fn assert_execution_failure(
    witnesses: &[(&str, &str)],
    tx: Tx,
) {
    let error =
        evaluate(SOURCE, &PARAMS, witnesses, tx).unwrap_err();
    assert_eq!(
        error.stage, "execution",
        "unexpected fixture failure: {error:?}"
    );
}

// ---- Acceptance: every two-key subset of the three contract keys ----

#[test]
fn accept_keys_1_and_2() {
    let witnesses = witnesses("Some(@SIG1)", "Some(@SIG2)", "None");
    assert!(evaluate(SOURCE, &PARAMS, &witnesses, Tx::default()).is_ok());
}

#[test]
fn accept_keys_1_and_3() {
    let witnesses = witnesses("Some(@SIG1)", "None", "Some(@SIG3)");
    assert!(evaluate(SOURCE, &PARAMS, &witnesses, Tx::default()).is_ok());
}

#[test]
fn accept_keys_2_and_3() {
    let witnesses = witnesses("None", "Some(@SIG2)", "Some(@SIG3)");
    assert!(evaluate(SOURCE, &PARAMS, &witnesses, Tx::default()).is_ok());
}

// ---- Rejection: zero or one signature ----

#[test]
fn reject_no_signatures() {
    assert_execution_failure(
        &witnesses("None", "None", "None"),
        Tx::default(),
    );
}

#[test]
fn reject_single_key_1() {
    assert_execution_failure(
        &witnesses("Some(@SIG1)", "None", "None"),
        Tx::default(),
    );
}

#[test]
fn reject_single_key_2() {
    assert_execution_failure(
        &witnesses("None", "Some(@SIG2)", "None"),
        Tx::default(),
    );
}

#[test]
fn reject_single_key_3() {
    assert_execution_failure(
        &witnesses("None", "None", "Some(@SIG3)"),
        Tx::default(),
    );
}

// ---- Rejection: more than two valid signatures ----

#[test]
fn reject_three_valid_signatures() {
    // The gate is "exactly two": all three valid still fails.
    assert_execution_failure(
        &witnesses("Some(@SIG1)", "Some(@SIG2)", "Some(@SIG3)"),
        Tx::default(),
    );
}

// ---- Rejection: every supplied signature must verify ----

#[test]
fn reject_invalid_supplied_signature() {
    // One valid and one invalid: the invalid signature must reject.
    assert_execution_failure(
        &witnesses("Some(@SIG1)", "Some(@INVALID)", "None"),
        Tx::default(),
    );
}

#[test]
fn reject_two_valid_plus_one_invalid() {
    // Two valid signatures cannot compensate for an invalid third.
    assert_execution_failure(
        &witnesses("Some(@SIG1)", "Some(@SIG2)", "Some(@INVALID)"),
        Tx::default(),
    );
}

#[test]
fn reject_signature_from_non_contract_key() {
    // Key 4 is not one of the deployed keys; its valid signature over the
    // same digest does not satisfy slot 1.
    assert_execution_failure(
        &witnesses("Some(@SIG4)", "Some(@SIG2)", "None"),
        Tx::default(),
    );
}

#[test]
fn reject_altered_transaction() {
    // Signing is over the complete transaction digest; mutating an output
    // after signing invalidates every supplied signature.
    let witnesses = witnesses("Some(@SIG1)", "Some(@SIG2)", "None");
    assert_execution_failure(
        &witnesses,
        Tx { mutate_output_after_signing: true, ..Tx::default() },
    );
}

// ---- Rejection: degenerate deployment parameter ----

#[test]
fn reject_zero_threshold_deployment() {
    // THRESHOLD 0 would authorize a zero-signature spend; the deployment
    // guard must reject even a fully absent witness.
    let params = [
        ("PK1", "@PK1"),
        ("PK2", "@PK2"),
        ("PK3", "@PK3"),
        ("THRESHOLD", "0"),
    ];
    let error =
        evaluate(SOURCE, &params, &witnesses("None", "None", "None"), Tx::default())
            .unwrap_err();
    assert_eq!(
        error.stage, "execution",
        "unexpected fixture failure: {error:?}"
    );
}
