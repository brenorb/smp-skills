mod common;

use common::{evaluate, pubkey_hash, Tx};
use simplex::simplicityhl::elements::hashes::sha256;

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Key A (the secp256k1 generator's x-coordinate) is fixture key 1, so the
/// fixture's @SIG1 is a genuine key A signature, but over the generic sig_all digest.
const KEY_A: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";

#[test]
fn fixture_key_one_is_key_a() {
    let key_a_hash = format!(
        "0x{}",
        sha256::Hash::hash(&hex::decode(KEY_A).unwrap())
    );
    assert_eq!(pubkey_hash(1), key_a_hash, "fixture key 1 must be key A");
}

#[test]
fn rejects_key_a_signature_over_sig_all_digest() {
    // Valid BIP340 signature by key A, but over sig_all_hash rather than the policy digest.
    let failure = evaluate(SOURCE, &[], &[("SIG", "@SIG1")], Tx::default())
        .expect_err("sig_all signature must not satisfy the policy digest");
    assert_eq!(failure.stage, "execution", "unexpected failure: {failure:?}");
}

#[test]
fn rejects_signature_by_other_key() {
    let failure = evaluate(SOURCE, &[], &[("SIG", "@SIG2")], Tx::default())
        .expect_err("signature by a non-A key must reject");
    assert_eq!(failure.stage, "execution", "unexpected failure: {failure:?}");
}

#[test]
fn rejects_zero_signature() {
    let failure = evaluate(SOURCE, &[], &[("SIG", "@INVALID")], Tx::default())
        .expect_err("zero signature must reject");
    assert_eq!(failure.stage, "execution", "unexpected failure: {failure:?}");
}

#[test]
fn rejects_missing_witness() {
    let failure =
        evaluate(SOURCE, &[], &[], Tx::default()).expect_err("missing SIG witness must fail");
    assert_eq!(failure.stage, "satisfaction", "unexpected failure: {failure:?}");
}
