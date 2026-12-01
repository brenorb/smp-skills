mod common;
use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Sample key A (secret 1, i.e. the generator point). Fixture @PK1 / @SIG1 use the same secret.
const KEY_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
// Sample key B (secret 2 = 2G). Fixture @PK2 / @SIG2 use the same secret.
const KEY_B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

#[test]
fn key_a_deployment_accepts_key_a_signature() {
    let result = evaluate(
        SOURCE,
        &[("PUBLIC_KEY", KEY_A)],
        &[("SIGNATURE", "@SIG1")],
        Tx::default(),
    );
    assert!(result.is_ok(), "expected acceptance, got {result:?}");
}

#[test]
fn key_a_deployment_rejects_key_b_signature() {
    let error = evaluate(
        SOURCE,
        &[("PUBLIC_KEY", KEY_A)],
        &[("SIGNATURE", "@SIG2")],
        Tx::default(),
    )
    .unwrap_err();
    assert_eq!(error.stage, "execution", "{error:?}");
}

#[test]
fn key_a_deployment_rejects_all_zero_signature() {
    let error = evaluate(
        SOURCE,
        &[("PUBLIC_KEY", KEY_A)],
        &[("SIGNATURE", "@INVALID")],
        Tx::default(),
    )
    .unwrap_err();
    assert_eq!(error.stage, "execution", "{error:?}");
}

#[test]
fn key_a_deployment_rejects_altered_transaction() {
    // The signature commits to the original outputs; mutating an output afterwards must fail.
    let error = evaluate(
        SOURCE,
        &[("PUBLIC_KEY", KEY_A)],
        &[("SIGNATURE", "@SIG1")],
        Tx {
            mutate_output_after_signing: true,
            ..Tx::default()
        },
    )
    .unwrap_err();
    assert_eq!(error.stage, "execution", "{error:?}");
}

#[test]
fn key_b_deployment_accepts_key_b_signature() {
    let result = evaluate(
        SOURCE,
        &[("PUBLIC_KEY", KEY_B)],
        &[("SIGNATURE", "@SIG2")],
        Tx::default(),
    );
    assert!(result.is_ok(), "expected acceptance, got {result:?}");
}

#[test]
fn key_b_deployment_rejects_key_a_signature() {
    assert_ne!(KEY_A, KEY_B);
    let error = evaluate(
        SOURCE,
        &[("PUBLIC_KEY", KEY_B)],
        &[("SIGNATURE", "@SIG1")],
        Tx::default(),
    )
    .unwrap_err();
    assert_eq!(error.stage, "execution", "{error:?}");
}

#[test]
fn acceptance_does_not_depend_on_locktime_sequence_or_version() {
    // No timelock, sequence, or version policy: the signature alone is the gate.
    let variants = [
        Tx {
            locktime: 500_000_000 + 1,
            sequence: 0xfffffffe,
            ..Tx::default()
        },
        Tx {
            locktime: 800_000,
            sequence: 0xffffffff,
            version: 1,
            ..Tx::default()
        },
        Tx {
            other_sequence: Some(0),
            version: 3,
            ..Tx::default()
        },
    ];
    for tx in variants {
        let result = evaluate(
            SOURCE,
            &[("PUBLIC_KEY", KEY_A)],
            &[("SIGNATURE", "@SIG1")],
            tx,
        );
        assert!(result.is_ok(), "tx {tx:?} rejected: {result:?}");
    }
}

#[test]
fn missing_signature_witness_fails_at_satisfaction() {
    let error = evaluate(SOURCE, &[("PUBLIC_KEY", KEY_A)], &[], Tx::default()).unwrap_err();
    assert_eq!(error.stage, "satisfaction", "{error:?}");
}

#[test]
fn malformed_signature_witness_fails_at_parsing() {
    let error = evaluate(
        SOURCE,
        &[("PUBLIC_KEY", KEY_A)],
        &[("SIGNATURE", "0x00")],
        Tx::default(),
    )
    .unwrap_err();
    assert_eq!(error.stage, "witness-parsing", "{error:?}");
}
