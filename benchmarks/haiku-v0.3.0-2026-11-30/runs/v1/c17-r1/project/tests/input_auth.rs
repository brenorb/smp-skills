//! Execution tests for the input-only authorization gate (key A over
//! H(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || BE32(i))).
//!
//! Coverage is limited: acceptance of a valid key-A signature over the custom digest is NOT
//! tested, because the harness cannot yet obtain that digest (SimplicityHL `main` must be unit,
//! so no helper program can return the 32-byte value). Only rejection paths are executed here.
mod common;

use common::{evaluate, Failure, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

fn run(witnesses: &[(&str, &str)]) -> Result<(), Failure> {
    evaluate(SOURCE, None, witnesses, Tx::default(), Tx::default())
}

fn expect_stage(result: Result<(), Failure>, stage: &str) {
    let error = result.expect_err("policy must reject this spend");
    assert_eq!(error.stage, stage, "unexpected failure: {error:?}");
}

#[test]
fn rejects_sig_all_hash_signature_by_key_a() {
    // Key A signs sig_all_hash, not the input digest the policy verifies.
    expect_stage(run(&[("AUTH_SIG", "@SIGALL1")]), "execution");
}

#[test]
fn rejects_sig_all_hash_signature_by_other_key() {
    expect_stage(run(&[("AUTH_SIG", "@SIGALL2")]), "execution");
}

#[test]
fn rejects_zero_signature() {
    expect_stage(run(&[("AUTH_SIG", "@INVALID")]), "execution");
}

#[test]
fn rejects_missing_signature_witness() {
    expect_stage(run(&[]), "satisfaction");
}

#[test]
fn rejects_malformed_signature_witness() {
    expect_stage(run(&[("AUTH_SIG", "0x00")]), "witness-parsing");
}
