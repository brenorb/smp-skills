//! Execution tests for simf/contract.simf: key A must sign
//! H(P || BE32(current_sequence) || annex_encoding || outputs_hash || issuances_hash || output_surjection_proofs_hash).
//!
//! Limitation: the native jet values (outputs_hash, issuances_hash, output_surjection_proofs_hash)
//! are not exposed to Rust by the fixture, and a `main` cannot output a value to read back,
//! so the test cannot compute the exact digest and sign it. Positive acceptance of the requested
//! digest is therefore NOT executed here. Instead:
//!   * `control_*` tests run the same program with the digest replaced by `jet::sig_all_hash()`,
//!     showing that the harness accepts a valid BIP340 signature end to end;
//!   * `contract_*` tests check that the requested program rejects every signature that is not a
//!     valid key-A signature over the real digest (wrong message, wrong key, invalid, missing,
//!     native sighash signature).
//! Fixture key 1 is secret 1, whose x-only key is A (79be...); fixture key 2 is B (c604...).

mod common;
use common::{evaluate, evaluate_digest, Failure, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Test-only deployment values for P and annex_encoding (C15's values were not supplied).
const PREFIX: &str = "0xabcdef01abcdef01abcdef01abcdef01abcdef01abcdef01abcdef01abcdef01";
const ANNEX: &str = "0x1234567812345678123456781234567812345678123456781234567812345678";

const DIGEST_CALL: &str = "signed_digest(param::PREFIX, param::ANNEX_ENCODING)";

fn args() -> [(&'static str, &'static str); 2] {
    [("PREFIX", PREFIX), ("ANNEX_ENCODING", ANNEX)]
}

/// Same program with the requested digest replaced by the native sig_all_hash (harness control only).
fn control_source() -> String {
    assert!(SOURCE.contains(DIGEST_CALL), "digest call not found in contract");
    SOURCE.replace(DIGEST_CALL, "jet::sig_all_hash()")
}

fn expect_execution_reject(result: Result<(), Failure>) {
    match result {
        Ok(()) => panic!("expected rejection, but the spend was accepted"),
        Err(e) => assert_eq!(e.stage, "execution", "unexpected failure: {e:?}"),
    }
}

// ---- Harness controls: the same execution path accepts a valid signature ----

#[test]
fn control_accepts_key_a_signature_over_sig_all_hash() {
    let src = control_source();
    let result = evaluate(&src, &args(), &[("SIG", "@SIG1")], Tx::default());
    assert!(result.is_ok(), "control valid signature rejected: {result:?}");
}

#[test]
fn control_rejects_invalid_signature() {
    let src = control_source();
    expect_execution_reject(evaluate(&src, &args(), &[("SIG", "@INVALID")], Tx::default()));
}

#[test]
fn control_rejects_key_b_signature_over_sig_all_hash() {
    let src = control_source();
    expect_execution_reject(evaluate(&src, &args(), &[("SIG", "@SIG2")], Tx::default()));
}

// ---- Requested contract: must reject everything except key A over the real digest ----

#[test]
fn contract_rejects_key_a_signature_over_native_sighash() {
    // A valid key-A signature over sig_all_hash is not a signature over the requested digest.
    expect_execution_reject(evaluate(SOURCE, &args(), &[("SIG", "@SIG1")], Tx::default()));
}

#[test]
fn contract_rejects_key_a_signature_over_other_message() {
    let msg = [0x42u8; 32];
    expect_execution_reject(evaluate_digest(
        SOURCE,
        &args(),
        &[("SIG", "@SIG1")],
        msg,
        Tx::default(),
    ));
}

#[test]
fn contract_rejects_key_b_signature() {
    let msg = [0x42u8; 32];
    expect_execution_reject(evaluate_digest(
        SOURCE,
        &args(),
        &[("SIG", "@SIG2")],
        msg,
        Tx::default(),
    ));
}

#[test]
fn contract_rejects_invalid_signature() {
    expect_execution_reject(evaluate(SOURCE, &args(), &[("SIG", "@INVALID")], Tx::default()));
}

#[test]
fn contract_rejects_missing_signature() {
    let err = evaluate(SOURCE, &args(), &[], Tx::default())
        .expect_err("missing witness must not be accepted");
    assert_eq!(err.stage, "satisfaction", "unexpected failure: {err:?}");
}
