mod common;
use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Sample deployment keys from the request. Fixture secret 1 is the generator point,
// whose x-only key is A; secret 2 is B; secret 3 is C. The positive A test below
// only passes if the fixture's @SIG1 really verifies under the literal A.
const KEY_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const KEY_B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

// ---- acceptance ----

#[test]
fn accepts_signature_by_key_a_over_native_digest() {
    let r = evaluate(SOURCE, &[("PUBLIC_KEY", KEY_A)], &[("SIGNATURE", "@SIG1")], Tx::default());
    assert!(r.is_ok(), "expected acceptance, got {r:?}");
}

#[test]
fn accepts_key_a_with_other_locktime_sequence_and_version() {
    let tx = Tx { locktime: 500_000, sequence: 0, version: 1, ..Tx::default() };
    let r = evaluate(SOURCE, &[("PUBLIC_KEY", KEY_A)], &[("SIGNATURE", "@SIG1")], tx);
    assert!(r.is_ok(), "expected acceptance, got {r:?}");
}

#[test]
fn accepts_with_additional_unrelated_input() {
    let tx = Tx { other_sequence: Some(0xffffffff), ..Tx::default() };
    let r = evaluate(SOURCE, &[("PUBLIC_KEY", KEY_A)], &[("SIGNATURE", "@SIG1")], tx);
    assert!(r.is_ok(), "expected acceptance, got {r:?}");
}

#[test]
fn parameter_is_really_used_key_b_accepts_b_signature() {
    let r = evaluate(SOURCE, &[("PUBLIC_KEY", KEY_B)], &[("SIGNATURE", "@SIG2")], Tx::default());
    assert!(r.is_ok(), "expected acceptance, got {r:?}");
}

// ---- rejection: signature/key mismatch ----

#[test]
fn rejects_signature_by_other_key() {
    let e = evaluate(SOURCE, &[("PUBLIC_KEY", KEY_A)], &[("SIGNATURE", "@SIG2")], Tx::default())
        .unwrap_err();
    assert_eq!(e.stage, "execution", "unexpected failure: {e:?}");
}

#[test]
fn rejects_key_a_signature_when_parameter_is_key_b() {
    let e = evaluate(SOURCE, &[("PUBLIC_KEY", KEY_B)], &[("SIGNATURE", "@SIG1")], Tx::default())
        .unwrap_err();
    assert_eq!(e.stage, "execution", "unexpected failure: {e:?}");
}

#[test]
fn rejects_all_zero_signature() {
    let e = evaluate(SOURCE, &[("PUBLIC_KEY", KEY_A)], &[("SIGNATURE", "@INVALID")], Tx::default())
        .unwrap_err();
    assert_eq!(e.stage, "execution", "unexpected failure: {e:?}");
}

// ---- rejection: transaction commitment ----

#[test]
fn rejects_when_output_changed_after_signing() {
    let tx = Tx { mutate_output_after_signing: true, ..Tx::default() };
    let e = evaluate(SOURCE, &[("PUBLIC_KEY", KEY_A)], &[("SIGNATURE", "@SIG1")], tx)
        .unwrap_err();
    assert_eq!(e.stage, "execution", "unexpected failure: {e:?}");
}

// ---- rejection: interface errors (not authorization) ----

#[test]
fn rejects_missing_signature_witness() {
    let e = evaluate(SOURCE, &[("PUBLIC_KEY", KEY_A)], &[], Tx::default()).unwrap_err();
    assert_eq!(e.stage, "satisfaction", "unexpected failure: {e:?}");
}

#[test]
fn rejects_malformed_signature_witness() {
    let e = evaluate(SOURCE, &[("PUBLIC_KEY", KEY_A)], &[("SIGNATURE", "0x1234")], Tx::default())
        .unwrap_err();
    assert_eq!(e.stage, "witness-parsing", "unexpected failure: {e:?}");
}

#[test]
fn rejects_missing_public_key_argument() {
    let e = evaluate(SOURCE, &[], &[("SIGNATURE", "@SIG1")], Tx::default()).unwrap_err();
    assert_eq!(e.stage, "arguments", "unexpected failure: {e:?}");
}
