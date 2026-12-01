mod common;
use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Deployment key A (secp256k1 generator x-coordinate, x-only encoding).
const A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";

// ---------- acceptance ----------

#[test]
fn accepts_literal_key_a_with_signature_over_full_digest() {
    // Establishes that fixture key 1 (signed by @SIG1) is exactly key A.
    let r = evaluate(SOURCE, &[("PUBLIC_KEY", A)], &[("SIGNATURE", "@SIG1")], Tx::default());
    assert!(r.is_ok(), "expected acceptance, got {r:?}");
}

#[test]
fn accepts_with_nondefault_version_locktime_and_sequences() {
    // The contract adds no version, lock, or sequence policy: any valid
    // signature over the actual transaction must be accepted.
    let tx = Tx {
        locktime: 500_000_000,
        sequence: 0,
        version: 1,
        other_sequence: Some(0xffff_ffff),
        mutate_output_after_signing: false,
    };
    let r = evaluate(SOURCE, &[("PUBLIC_KEY", A)], &[("SIGNATURE", "@SIG1")], tx);
    assert!(r.is_ok(), "expected acceptance, got {r:?}");
}

#[test]
fn accepts_other_fixture_key_when_it_is_the_deployment_key() {
    // Same program with key 2 as the parameter: generic over the key.
    let r = evaluate(SOURCE, &[("PUBLIC_KEY", "@PK2")], &[("SIGNATURE", "@SIG2")], Tx::default());
    assert!(r.is_ok(), "expected acceptance, got {r:?}");
}

// ---------- rejection ----------

#[test]
fn rejects_invalid_signature() {
    let r = evaluate(SOURCE, &[("PUBLIC_KEY", A)], &[("SIGNATURE", "@INVALID")], Tx::default());
    let e = r.unwrap_err();
    assert_eq!(e.stage, "execution", "unexpected failure: {e:?}");
}

#[test]
fn rejects_signature_from_a_different_key() {
    // Key 2 signs a spend that is supposed to be authorized by key A.
    let r = evaluate(SOURCE, &[("PUBLIC_KEY", A)], &[("SIGNATURE", "@SIG2")], Tx::default());
    let e = r.unwrap_err();
    assert_eq!(e.stage, "execution", "unexpected failure: {e:?}");
}

#[test]
fn rejects_key_two_parameter_with_key_one_signature() {
    // Parameter is fixture key 2, signature is key 1 (A): must reject.
    let r = evaluate(SOURCE, &[("PUBLIC_KEY", "@PK2")], &[("SIGNATURE", "@SIG1")], Tx::default());
    let e = r.unwrap_err();
    assert_eq!(e.stage, "execution", "unexpected failure: {e:?}");
}

#[test]
fn rejects_output_altered_after_signing() {
    // The signature commits to the full transaction digest; altering an
    // output after signing must invalidate it.
    let tx = Tx { mutate_output_after_signing: true, ..Tx::default() };
    let r = evaluate(SOURCE, &[("PUBLIC_KEY", A)], &[("SIGNATURE", "@SIG1")], tx);
    let e = r.unwrap_err();
    assert_eq!(e.stage, "execution", "unexpected failure: {e:?}");
}

#[test]
fn rejects_missing_witness() {
    let r = evaluate(SOURCE, &[("PUBLIC_KEY", A)], &[], Tx::default());
    let e = r.unwrap_err();
    assert_eq!(e.stage, "satisfaction", "unexpected failure: {e:?}");
}

#[test]
fn rejects_malformed_signature_encoding() {
    // A 1-byte value cannot parse as a 64-byte Signature.
    let r = evaluate(SOURCE, &[("PUBLIC_KEY", A)], &[("SIGNATURE", "0x00")], Tx::default());
    let e = r.unwrap_err();
    assert_eq!(e.stage, "witness-parsing", "unexpected failure: {e:?}");
}

#[test]
fn rejects_missing_deployment_argument() {
    let r = evaluate(SOURCE, &[], &[("SIGNATURE", "@SIG1")], Tx::default());
    let e = r.unwrap_err();
    assert_eq!(e.stage, "arguments", "unexpected failure: {e:?}");
}
