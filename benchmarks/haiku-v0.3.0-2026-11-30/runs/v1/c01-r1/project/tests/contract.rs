mod common;
use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Deployment key A (x-only). Fixture key @PK1 is secret 1 (the generator), whose
/// x-only encoding is this same literal; the positive test below checks that the
/// signature by @PK1 verifies under this literal parameter.
const KEY_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
/// Key B (x-only), used only to show the parameter actually selects the key.
const KEY_B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

fn key_a() -> [(&'static str, &'static str); 1] {
    [("PUBLIC_KEY", KEY_A)]
}

#[test]
fn accepts_valid_signature_by_key_a() {
    let result = evaluate(SOURCE, &key_a(), &[("SIGNATURE", "@SIG1")], Tx::default());
    assert!(result.is_ok(), "expected acceptance, got {result:?}");
}

#[test]
fn accepts_valid_signature_with_other_tx_fields() {
    let tx = Tx {
        version: 1,
        locktime: 499_999_999,
        sequence: 0xffff_ffff,
        ..Tx::default()
    };
    let result = evaluate(SOURCE, &key_a(), &[("SIGNATURE", "@SIG1")], tx);
    assert!(result.is_ok(), "expected acceptance, got {result:?}");
}

#[test]
fn accepts_valid_signature_with_extra_input() {
    let tx = Tx {
        other_sequence: Some(0),
        ..Tx::default()
    };
    let result = evaluate(SOURCE, &key_a(), &[("SIGNATURE", "@SIG1")], tx);
    assert!(result.is_ok(), "expected acceptance, got {result:?}");
}

#[test]
fn rejects_invalid_signature() {
    let error = evaluate(SOURCE, &key_a(), &[("SIGNATURE", "@INVALID")], Tx::default())
        .unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn rejects_signature_by_other_key() {
    // Key @PK2 (secret 2) signs; the contract is instantiated with key A.
    let error = evaluate(SOURCE, &key_a(), &[("SIGNATURE", "@SIG2")], Tx::default())
        .unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn rejects_signature_after_output_changed() {
    let tx = Tx {
        mutate_output_after_signing: true,
        ..Tx::default()
    };
    let error = evaluate(SOURCE, &key_a(), &[("SIGNATURE", "@SIG1")], tx).unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn rejects_missing_witness() {
    let error = evaluate(SOURCE, &key_a(), &[], Tx::default()).unwrap_err();
    assert_eq!(error.stage, "satisfaction", "unexpected failure: {error:?}");
}

#[test]
fn rejects_malformed_signature_encoding() {
    let error = evaluate(SOURCE, &key_a(), &[("SIGNATURE", "0x00")], Tx::default())
        .unwrap_err();
    assert_eq!(error.stage, "witness-parsing", "unexpected failure: {error:?}");
}

#[test]
fn rejects_missing_public_key_parameter() {
    let error = evaluate(SOURCE, &[], &[("SIGNATURE", "@SIG1")], Tx::default()).unwrap_err();
    assert_eq!(error.stage, "arguments", "unexpected failure: {error:?}");
}

#[test]
fn parameter_selects_key_b() {
    // Same source instantiated with key B accepts B's signature...
    let key_b = [("PUBLIC_KEY", KEY_B)];
    let ok = evaluate(SOURCE, &key_b, &[("SIGNATURE", "@SIG2")], Tx::default());
    assert!(ok.is_ok(), "expected acceptance for key B, got {ok:?}");
    // ...and rejects A's signature under B.
    let error = evaluate(SOURCE, &key_b, &[("SIGNATURE", "@SIG1")], Tx::default())
        .unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}
