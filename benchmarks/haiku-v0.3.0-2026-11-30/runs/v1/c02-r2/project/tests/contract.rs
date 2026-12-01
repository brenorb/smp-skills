mod common;
use common::{evaluate, pubkey_hash, Failure, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
// SHA256 of the 32-byte x-only key for secret 1 (== sample key A). Verified by the probe.
const EXPECTED: &str = "0x132f39a98c31baaddba6525f5d43f2954472097fa15265f45130bfdb70e51def";

fn run(expected: &str, public_key: &str, signature: &str, tx: Tx) -> Result<(), Failure> {
    evaluate(
        SOURCE,
        &[("EXPECTED_KEY_HASH", expected)],
        &[("PUBLIC_KEY", public_key), ("SIGNATURE", signature)],
        tx,
    )
}

#[test]
fn fixture_key_one_hash_matches_requested_literal() {
    assert_eq!(pubkey_hash(1), EXPECTED);
}

#[test]
fn accepts_expected_key_with_valid_signature() {
    assert!(run(EXPECTED, "@PK1", "@SIG1", Tx::default()).is_ok());
}

#[test]
fn accepts_expected_key_across_transaction_shapes() {
    // The policy inspects only key hash and signature: version, locktime, and extra inputs are unconstrained.
    let v1 = Tx { version: 1, ..Tx::default() };
    let locked = Tx { locktime: 500_000, sequence: 0xfffffffe, ..Tx::default() };
    let two_inputs = Tx { other_sequence: Some(0), ..Tx::default() };
    assert!(run(EXPECTED, "@PK1", "@SIG1", v1).is_ok());
    assert!(run(EXPECTED, "@PK1", "@SIG1", locked).is_ok());
    assert!(run(EXPECTED, "@PK1", "@SIG1", two_inputs).is_ok());
}

#[test]
fn rejects_invalid_signature_from_expected_key() {
    let err = run(EXPECTED, "@PK1", "@INVALID", Tx::default()).unwrap_err();
    assert_eq!(err.stage, "execution", "{err:?}");
}

#[test]
fn rejects_signature_by_other_key_under_expected_key_reveal() {
    // Reveal key 1 (hash matches) but sign with key 2: BIP340 verify must fail.
    let err = run(EXPECTED, "@PK1", "@SIG2", Tx::default()).unwrap_err();
    assert_eq!(err.stage, "execution", "{err:?}");
}

#[test]
fn rejects_wrong_key_even_with_its_own_valid_signature() {
    // Key 2 is validly signed, but its hash must differ from the requested literal.
    let other_hash = pubkey_hash(2);
    assert_ne!(other_hash, EXPECTED, "fixture key 2 unexpectedly matches the target hash");
    let err = run(EXPECTED, "@PK2", "@SIG2", Tx::default()).unwrap_err();
    assert_eq!(err.stage, "execution", "{err:?}");
}

#[test]
fn rejects_signature_altered_after_signing() {
    // Signature is over the original transaction; output value changed afterwards.
    let tx = Tx { mutate_output_after_signing: true, ..Tx::default() };
    let err = run(EXPECTED, "@PK1", "@SIG1", tx).unwrap_err();
    assert_eq!(err.stage, "execution", "{err:?}");
}

#[test]
fn hash_is_a_deployment_parameter_not_a_witness() {
    // Changing the deployed parameter to key 2's hash makes key 2 the accepted key.
    let key2_hash = pubkey_hash(2);
    assert!(run(&key2_hash, "@PK2", "@SIG2", Tx::default()).is_ok());
    // ...and key 1 is then rejected under that deployment.
    let err = run(&key2_hash, "@PK1", "@SIG1", Tx::default()).unwrap_err();
    assert_eq!(err.stage, "execution", "{err:?}");
}

#[test]
fn rejects_missing_signature_witness() {
    let err = evaluate(
        SOURCE,
        &[("EXPECTED_KEY_HASH", EXPECTED)],
        &[("PUBLIC_KEY", "@PK1")],
        Tx::default(),
    )
    .unwrap_err();
    assert_eq!(err.stage, "satisfaction", "{err:?}");
}

#[test]
fn rejects_malformed_signature_witness() {
    let err = run(EXPECTED, "@PK1", "0x00", Tx::default()).unwrap_err();
    assert_eq!(err.stage, "witness-parsing", "{err:?}");
}
