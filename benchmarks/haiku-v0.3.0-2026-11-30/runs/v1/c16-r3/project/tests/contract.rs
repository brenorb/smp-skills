mod common;
use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

fn assert_execution_rejects(witness: &[(&str, &str)], tx: Tx) {
    let error = evaluate(SOURCE, &[], witness, tx).unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure stage: {error:?}");
}

// Key A is the secp256k1 generator (secret 1), so the fixture's @SIG1 is key A's signature.
// It signs the native sig_all_hash, which is not the reduced digest this program verifies.
#[test]
fn key_a_standard_sighash_signature_is_rejected() {
    assert_execution_rejects(&[("SIG", "@SIG1")], Tx::default());
}

#[test]
fn key_a_standard_sighash_signature_rejected_across_transaction_shapes() {
    let shapes = [
        Tx { locktime: 500_000_123, ..Tx::default() },
        Tx { sequence: 0xffff_ffff, ..Tx::default() },
        Tx { sequence: 0x0000_0010, ..Tx::default() },
        Tx { version: 1, ..Tx::default() },
        Tx { other_sequence: Some(0), ..Tx::default() },
        Tx { mutate_output_after_signing: true, ..Tx::default() },
    ];
    for tx in shapes {
        assert_execution_rejects(&[("SIG", "@SIG1")], tx);
    }
}

#[test]
fn invalid_zero_signature_is_rejected() {
    assert_execution_rejects(&[("SIG", "@INVALID")], Tx::default());
}

#[test]
fn other_key_signature_is_rejected() {
    assert_execution_rejects(&[("SIG", "@SIG2")], Tx::default());
    assert_execution_rejects(&[("SIG", "@SIG3")], Tx::default());
}

#[test]
fn missing_signature_witness_fails_at_satisfaction() {
    let error = evaluate(SOURCE, &[], &[], Tx::default()).unwrap_err();
    assert_eq!(error.stage, "satisfaction", "unexpected failure: {error:?}");
}

#[test]
fn malformed_signature_witness_fails_at_parsing() {
    let error = evaluate(SOURCE, &[], &[("SIG", "0x00")], Tx::default()).unwrap_err();
    assert_eq!(error.stage, "witness-parsing", "unexpected failure: {error:?}");
}
