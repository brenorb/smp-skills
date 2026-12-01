mod common;
use common::{evaluate, pubkey_hash, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
/// Fixed expected hash from the request (literal in the program).
const LITERAL: &str = "0x132f39a98c31baaddba6525f5d43f2954472097fa15265f45130bfdb70e51def";

fn pk(i: usize) -> String {
    format!("@PK{i}")
}
fn sig(i: usize) -> String {
    format!("@SIG{i}")
}

#[test]
fn fixture_key1_hash_equals_requested_literal() {
    // Fixture key 1 is secret scalar 1, whose x-only key is sample key A.
    // Its 32-byte SHA256 equals the requested literal, so key 1 is the positive fixture.
    assert_eq!(pubkey_hash(1), LITERAL);
}

#[test]
fn accepts_matching_key_with_valid_signature() {
    let r = evaluate(SOURCE, &[], &[("PUBLIC_KEY", &pk(1)), ("SIGNATURE", &sig(1))], Tx::default());
    assert!(r.is_ok(), "{r:?}");
}

#[test]
fn accepts_matching_key_with_nonfinal_sequence_and_v1() {
    // Signature gate is independent of version/lock fields; the digest is taken from the
    // same environment that is signed, so these fields are committed and must still verify.
    let tx = Tx { locktime: 123_456, version: 1, ..Tx::default() };
    let r = evaluate(SOURCE, &[], &[("PUBLIC_KEY", "@PK1"), ("SIGNATURE", "@SIG1")], tx);
    assert!(r.is_ok(), "{r:?}");
}

#[test]
fn accepts_matching_key_with_second_input_present() {
    let tx = Tx { other_sequence: Some(0), ..Tx::default() };
    let r = evaluate(SOURCE, &[], &[("PUBLIC_KEY", "@PK1"), ("SIGNATURE", "@SIG1")], tx);
    assert!(r.is_ok(), "{r:?}");
}

#[test]
fn rejects_matching_key_with_invalid_signature() {
    let err = evaluate(SOURCE, &[], &[("PUBLIC_KEY", "@PK1"), ("SIGNATURE", "@INVALID")], Tx::default())
        .unwrap_err();
    assert_eq!(err.stage, "execution", "{err:?}");
}

#[test]
fn rejects_matching_key_with_signature_from_other_key() {
    let err = evaluate(SOURCE, &[], &[("PUBLIC_KEY", "@PK1"), ("SIGNATURE", "@SIG2")], Tx::default())
        .unwrap_err();
    assert_eq!(err.stage, "execution", "{err:?}");
}

#[test]
fn rejects_matching_key_when_transaction_altered_after_signing() {
    let tx = Tx { mutate_output_after_signing: true, ..Tx::default() };
    let err = evaluate(SOURCE, &[], &[("PUBLIC_KEY", "@PK1"), ("SIGNATURE", "@SIG1")], tx)
        .unwrap_err();
    assert_eq!(err.stage, "execution", "{err:?}");
}

#[test]
fn rejects_other_fixture_keys_even_with_their_own_valid_signatures() {
    // Each key 2..=8 signs the real digest correctly; only the fixed hash gate can reject.
    for i in 2..=8 {
        assert_ne!(pubkey_hash(i), LITERAL, "key {i} unexpectedly matches literal");
        let err = evaluate(SOURCE, &[], &[("PUBLIC_KEY", &pk(i)), ("SIGNATURE", &sig(i))], Tx::default())
            .unwrap_err();
        assert_eq!(err.stage, "execution", "key {i}: {err:?}");
    }
}

#[test]
fn rejects_missing_signature_witness() {
    let err = evaluate(SOURCE, &[], &[("PUBLIC_KEY", "@PK1")], Tx::default()).unwrap_err();
    assert_eq!(err.stage, "satisfaction", "{err:?}");
}

#[test]
fn rejects_missing_public_key_witness() {
    let err = evaluate(SOURCE, &[], &[("SIGNATURE", "@SIG1")], Tx::default()).unwrap_err();
    assert_eq!(err.stage, "satisfaction", "{err:?}");
}

#[test]
fn rejects_malformed_signature_encoding() {
    // A 1-byte value is not a [u8; 64] and must fail at witness parsing.
    let err = evaluate(SOURCE, &[], &[("PUBLIC_KEY", "@PK1"), ("SIGNATURE", "0x00")], Tx::default())
        .unwrap_err();
    assert_eq!(err.stage, "witness-parsing", "{err:?}");
}
