mod common;
use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Fixture key @PK1 is secret 1, whose x-only key is the literal A used by the contract.
// @SIG1 is therefore a valid BIP340 signature by A, but over the fixture's sighash_all
// digest, not over the custom digest H(P || input_hash || ... || surjection_hash).

#[test]
fn control_harness_accepts_valid_sighash_signature_for_key_a() {
    // Positive control for the signing/execution harness only: a gate over
    // sig_all_hash with the same key A. It does not test the contract's custom digest.
    const CONTROL: &str = "fn main() { let sig: Signature = witness::SIG; \
        jet::bip_0340_verify((0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798, jet::sig_all_hash()), sig); }";
    let result = evaluate(CONTROL, &[], &[("SIG", "@SIG1")], Tx::default());
    assert!(result.is_ok(), "control failed: {result:?}");
}

#[test]
fn rejects_valid_key_a_signature_over_sighash_all() {
    // Key A signs the wrong digest (sig_all_hash), so the custom-digest check must reject it.
    let error = evaluate(SOURCE, &[], &[("SIG", "@SIG1")], Tx::default()).unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn rejects_all_zero_signature() {
    let error = evaluate(SOURCE, &[], &[("SIG", "@INVALID")], Tx::default()).unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn rejects_signature_by_other_key() {
    // @SIG2 is by key B (secret 2); the gate is fixed to key A.
    let error = evaluate(SOURCE, &[], &[("SIG", "@SIG2")], Tx::default()).unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn rejects_key_a_signature_across_transaction_variants() {
    // Varying transaction fields must not turn the sighash_all signature into a valid one.
    let variants = [
        Tx { locktime: 500_000_001, ..Tx::default() },
        Tx { version: 1, ..Tx::default() },
        Tx { sequence: 0xffffffff, ..Tx::default() },
        Tx { other_sequence: Some(0xfffffffe), ..Tx::default() },
    ];
    for tx in variants {
        let error = evaluate(SOURCE, &[], &[("SIG", "@SIG1")], tx).unwrap_err();
        assert_eq!(error.stage, "execution", "unexpected failure for {tx:?}: {error:?}");
    }
}

#[test]
fn rejects_missing_witness() {
    let error = evaluate(SOURCE, &[], &[], Tx::default()).unwrap_err();
    assert_eq!(error.stage, "satisfaction", "unexpected failure: {error:?}");
}

#[test]
fn rejects_malformed_witness() {
    let error = evaluate(SOURCE, &[], &[("SIG", "0x00")], Tx::default()).unwrap_err();
    assert_eq!(error.stage, "witness-parsing", "unexpected failure: {error:?}");
}
