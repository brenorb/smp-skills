//! Execution tests for simf/contract.simf (the deliverable).
//!
//! Limitation: a valid acceptance witness requires a BIP340 signature over
//! H(G || T || E || BE32(i)), where T and E are native jet values (tap_env_hash,
//! input/output hashes). The offline harness cannot read those native values, so
//! no positive (valid-signature) execution case is produced here. Only rejection
//! cases are executed against the real program.
mod common;
use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

#[test]
fn compiles_and_takes_one_signature_witness() {
    // A wrong-length/invalid signature must reach execution (not compilation or
    // satisfaction), proving the program compiles and has the single `SIG` witness.
    let err = evaluate(SOURCE, &[], &[("SIG", "@INVALID")], Tx::default()).unwrap_err();
    assert_eq!(err.stage, "execution", "unexpected failure: {err:?}");
}

#[test]
fn rejects_zero_signature() {
    assert!(evaluate(SOURCE, &[], &[("SIG", "@INVALID")], Tx::default()).is_err());
}

#[test]
fn rejects_signature_by_other_key_over_native_digest() {
    // Fixture key 1 signs the native sig_all_hash, not the contract digest and not
    // the required key 9bef...; must be rejected.
    let err = evaluate(SOURCE, &[], &[("SIG", "@SIG1")], Tx::default()).unwrap_err();
    assert_eq!(err.stage, "execution", "unexpected failure: {err:?}");
}

#[test]
fn rejects_malformed_signature_encoding() {
    let err = evaluate(SOURCE, &[], &[("SIG", "0x00")], Tx::default()).unwrap_err();
    assert!(
        err.stage == "witness-parsing" || err.stage == "satisfaction",
        "unexpected failure: {err:?}"
    );
}

#[test]
fn rejects_when_output0_missing() {
    // Output0 must exist: with no outputs, output_hash(0) is None and unwrap fails.
    // Note: the signature is also invalid here, so this case alone cannot show the
    // output check is the cause; it is a rejection on the no-output path.
    let err = evaluate(
        SOURCE,
        &[],
        &[("SIG", "@INVALID")],
        Tx { no_output0: true, ..Tx::default() },
    )
    .unwrap_err();
    assert_eq!(err.stage, "execution", "unexpected failure: {err:?}");
}
