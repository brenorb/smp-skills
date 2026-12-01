//! Offline execution tests for `simf/contract.simf`.
//!
//! Policy under test: key A (`0x79be...1798`) must sign
//! H(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || BE32(i)).
//!
//! LIMITATION: the generic fixture signs the native `sig_all_hash`, and the
//! native environment hashes (E, inputs_hash, input_utxos_hash) are not exposed
//! to Rust (no public accessor on `ElementsEnv`/`CElementsTxEnv`; the
//! `CElementsTxEnv` fields are private). So these tests cannot construct a
//! valid key-A signature over the policy message. Acceptance of the policy
//! message is therefore NOT exercised here. The tests below are rejection
//! tests plus harness checks.
mod common;

use common::{Failure, evaluate, pubkey_hash};
use simplex::simplicityhl::elements::hashes::sha256;

const SOURCE: &str = include_str!("../simf/contract.simf");
/// Fixed key A from the request (secret key 1, i.e. the generator point).
const KEY_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";

fn assert_execution_rejected(result: Result<(), Failure>, what: &str) {
    match result {
        Ok(()) => panic!("{what}: expected rejection, but the spend was accepted"),
        Err(failure) => assert_eq!(
            failure.stage, "execution",
            "{what}: rejected at unexpected stage: {failure:?}"
        ),
    }
}

#[test]
fn harness_key_one_is_key_a() {
    // The fixture's @SIG1 / @PK1 is secret 1; its x-only key must equal A.
    let key_a = hex::decode(&KEY_A[2..]).unwrap();
    let key_a_hash = format!("0x{}", sha256::Hash::hash(&key_a));
    assert_eq!(pubkey_hash(1), key_a_hash);
    assert_ne!(pubkey_hash(2), key_a_hash);
}

#[test]
fn invalid_signature_is_rejected() {
    let result = evaluate(SOURCE, &[], &[("SIG", "@INVALID")], Default::default());
    assert_execution_rejected(result, "all-zero signature");
}

#[test]
fn other_key_signature_is_rejected() {
    let result = evaluate(SOURCE, &[], &[("SIG", "@SIG2")], Default::default());
    assert_execution_rejected(result, "signature by key 2");
}

#[test]
fn sig_all_hash_signature_by_key_a_is_rejected() {
    // Key A signs the native sig_all_hash, not the policy message. The contract
    // must not accept a plain transaction-digest signature.
    let result = evaluate(SOURCE, &[], &[("SIG", "@SIG1")], Default::default());
    assert_execution_rejected(result, "key-A signature over sig_all_hash");
}

#[test]
fn missing_witness_fails_at_satisfaction() {
    let result = evaluate(SOURCE, &[], &[], Default::default());
    let failure = result.expect_err("missing SIG witness must not succeed");
    assert_eq!(failure.stage, "satisfaction", "{failure:?}");
}
