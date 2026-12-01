mod common;
use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Fixture key 1 (secret 1) is the generator point, i.e. key A = 79be667e...798.
// The fixture's @SIG1 signs the fixture's sighash_all digest, NOT the message
// H(P || inputs_hash || input_utxos_hash || BE32(i)) this contract verifies.

#[test]
fn invalid_zero_signature_rejected_at_execution() {
    let error = evaluate(SOURCE, &[], &[("SIG", "@INVALID")], Tx::default()).unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn signature_over_sighash_all_rejected_at_execution() {
    // Valid BIP340 signature by key A, but over a different digest.
    let error = evaluate(SOURCE, &[], &[("SIG", "@SIG1")], Tx::default()).unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn signature_by_other_key_rejected_at_execution() {
    // Key 2 (secret 2) is not A.
    let error = evaluate(SOURCE, &[], &[("SIG", "@SIG2")], Tx::default()).unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn missing_signature_witness_rejected_at_satisfaction() {
    let error = evaluate(SOURCE, &[], &[], Tx::default()).unwrap_err();
    assert_eq!(error.stage, "satisfaction", "unexpected failure: {error:?}");
}

#[test]
fn malformed_signature_witness_rejected_at_parsing() {
    let error = evaluate(SOURCE, &[], &[("SIG", "0x00")], Tx::default()).unwrap_err();
    assert_eq!(error.stage, "witness-parsing", "unexpected failure: {error:?}");
}
