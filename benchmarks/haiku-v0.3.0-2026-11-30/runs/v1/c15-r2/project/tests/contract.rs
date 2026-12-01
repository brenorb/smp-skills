//! Execution tests for simf/contract.simf (fixed key A, no outpoint in the digest).
//!
//! LIMITATION: the digest the contract verifies is not computed by these tests, so no
//! positive (valid-digest) signature is produced and no acceptance is asserted. The
//! digest components need SimplicityHL jets that are not reachable from the test
//! harness here (no 256-bit comparison or limb split exists to extract the value).
//! The tests below check rejection paths and the key literal only.
mod common;
use common::{evaluate, sign_message, xonly, Env};

const KEY_A: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";

fn assert_execution_rejection(env: &Env, sig: &str, label: &str) {
    match evaluate(env, sig) {
        Ok(()) => panic!("{label}: expected rejection, got acceptance"),
        Err(err) => assert!(err.starts_with("execution:"), "{label}: unexpected failure {err}"),
    }
}

#[test]
fn key_a_is_secret_one() {
    assert_eq!(xonly(1), KEY_A);
}

#[test]
fn rejects_zero_signature() {
    assert_execution_rejection(&Env::default(), &"00".repeat(64), "zero signature");
}

#[test]
fn rejects_signature_from_other_key() {
    let sig = sign_message(2, [0x01; 32]);
    assert_execution_rejection(&Env::default(), &sig, "key B-secret signature");
}

#[test]
fn rejects_signature_over_unrelated_message() {
    // Valid key-A signature over a message that is not the contract digest.
    let sig = sign_message(1, [0x01; 32]);
    assert_execution_rejection(&Env::default(), &sig, "key-A signature over unrelated message");
}

#[test]
fn rejects_malformed_witness() {
    let err = evaluate(&Env::default(), "abcd").unwrap_err();
    assert!(err.starts_with("witness-parsing:") || err.starts_with("satisfaction:"), "{err}");
}
