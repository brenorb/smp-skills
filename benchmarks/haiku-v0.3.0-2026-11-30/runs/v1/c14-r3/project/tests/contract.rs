//! Execution tests for `simf/contract.simf` (custom signature by fixed key A over the
//! custom message m) and a harness control program.
//!
//! LIMITATION: the harness cannot produce a signature over the custom message m, so no
//! test here shows acceptance of a correct custom-message signature. Rejections below
//! use signatures over `sig_all_hash` or invalid bytes, which the contract must refuse.

mod common;
use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Control: same key A, but verifies over `sig_all_hash`. Proves the harness's signing
/// and execution path accepts a correct signature.
const CONTROL_SIG_ALL: &str = "fn main() {
    let pk: Pubkey = 0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798;
    let sig: Signature = witness::SIG;
    jet::bip_0340_verify((pk, jet::sig_all_hash()), sig);
}";

fn expect_execution_rejection(source: &str, witness: &str) {
    let err = evaluate(source, Tx::default(), Tx::default(), &[("SIG", witness)])
        .expect_err("expected rejection");
    assert_eq!(err.stage, "execution", "unexpected failure stage: {err:?}");
}

#[test]
fn control_accepts_valid_key_a_signature_over_sig_all_hash() {
    evaluate(CONTROL_SIG_ALL, Tx::default(), Tx::default(), &[("SIG", "@SH1")])
        .expect("harness control must accept a valid signature");
}

#[test]
fn control_rejects_key_b_signature_over_sig_all_hash() {
    expect_execution_rejection(CONTROL_SIG_ALL, "@SH2");
}

#[test]
fn contract_rejects_signature_over_sig_all_hash() {
    expect_execution_rejection(SOURCE, "@SH1");
}

#[test]
fn contract_rejects_signature_from_other_key() {
    expect_execution_rejection(SOURCE, "@SH2");
}

#[test]
fn contract_rejects_invalid_zero_signature() {
    expect_execution_rejection(SOURCE, "@INVALID");
}

#[test]
fn contract_rejects_missing_witness() {
    let err = evaluate(SOURCE, Tx::default(), Tx::default(), &[])
        .expect_err("expected rejection without witness");
    assert_eq!(err.stage, "satisfaction", "unexpected failure stage: {err:?}");
}

#[test]
fn contract_rejects_malformed_witness_encoding() {
    let err = evaluate(SOURCE, Tx::default(), Tx::default(), &[("SIG", "0x00")])
        .expect_err("expected rejection for short signature");
    assert_eq!(err.stage, "witness-parsing", "unexpected failure stage: {err:?}");
}
