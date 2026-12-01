mod common;
use common::{evaluate, pubkey_hash, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
const EXPECTED_HASH: &str = "0x132f39a98c31baaddba6525f5d43f2954472097fa15265f45130bfdb70e51def";

#[test]
fn fixture_key_one_matches_expected_hash() {
    // Fixture key 1 is the only fixture key whose SHA256 equals the requested literal.
    assert_eq!(pubkey_hash(1), EXPECTED_HASH);
    for i in 2..=8 {
        assert_ne!(pubkey_hash(i), EXPECTED_HASH, "PK{i} unexpectedly matches");
    }
}

#[test]
fn accepts_matching_key_with_valid_signature() {
    let witness = [("PUBLIC_KEY", "@PK1"), ("SIGNATURE", "@SIG1")];
    let result = evaluate(SOURCE, &[], &witness, Tx::default());
    assert!(result.is_ok(), "expected acceptance: {result:?}");
}

#[test]
fn accepts_regardless_of_locktime_and_sequence() {
    // The policy has no timelock: any lock_time/sequence/version with a valid spend passes.
    let witness = [("PUBLIC_KEY", "@PK1"), ("SIGNATURE", "@SIG1")];
    let tx = Tx { locktime: 123_456, sequence: 0xffff_ffff, version: 1, ..Tx::default() };
    let result = evaluate(SOURCE, &[], &witness, tx);
    assert!(result.is_ok(), "expected acceptance: {result:?}");
}

#[test]
fn rejects_valid_signature_from_key_with_wrong_hash() {
    // PK2 signs correctly, but its hash is not the expected one: the hash gate must reject it.
    assert_ne!(pubkey_hash(2), EXPECTED_HASH);
    let witness = [("PUBLIC_KEY", "@PK2"), ("SIGNATURE", "@SIG2")];
    let error = evaluate(SOURCE, &[], &witness, Tx::default()).unwrap_err();
    assert_eq!(error.stage, "execution", "{error:?}");
}

#[test]
fn rejects_invalid_signature_for_matching_key() {
    let witness = [("PUBLIC_KEY", "@PK1"), ("SIGNATURE", "@INVALID")];
    let error = evaluate(SOURCE, &[], &witness, Tx::default()).unwrap_err();
    assert_eq!(error.stage, "execution", "{error:?}");
}

#[test]
fn rejects_signature_of_other_key_for_matching_hash() {
    // The revealed key hashes correctly, but the signature is by a different key.
    let witness = [("PUBLIC_KEY", "@PK1"), ("SIGNATURE", "@SIG2")];
    let error = evaluate(SOURCE, &[], &witness, Tx::default()).unwrap_err();
    assert_eq!(error.stage, "execution", "{error:?}");
}

#[test]
fn rejects_signature_over_altered_transaction() {
    let witness = [("PUBLIC_KEY", "@PK1"), ("SIGNATURE", "@SIG1")];
    let tx = Tx { mutate_output_after_signing: true, ..Tx::default() };
    let error = evaluate(SOURCE, &[], &witness, tx).unwrap_err();
    assert_eq!(error.stage, "execution", "{error:?}");
}

#[test]
fn rejects_malformed_public_key_encoding() {
    // A 1-byte public key cannot parse as Pubkey (u256).
    let witness = [("PUBLIC_KEY", "0x01"), ("SIGNATURE", "@SIG1")];
    let error = evaluate(SOURCE, &[], &witness, Tx::default()).unwrap_err();
    assert!(
        error.stage == "witness-parsing" || error.stage == "satisfaction",
        "{error:?}"
    );
}
