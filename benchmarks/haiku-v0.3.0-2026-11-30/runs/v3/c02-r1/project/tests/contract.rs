mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// The expected key hash fixed in the source, without the `0x` prefix.
const FIXED_KEY_HASH: &str = "132f39a98c31baaddba6525f5d43f2954472097fa15265f45130bfdb70e51def";

/// One spend of the deployed source: the revealed key and signature are SimplicityHL literals
/// such as `@PK1` (x-only key of test secret 1) and `@SIG1` (signature over sig_all_hash).
fn spend<'a>(key: &str, sig: &str) -> Spend<'a> {
    Spend::new(SOURCE).witness("PUBLIC_KEY", key).witness("SIGNATURE", sig)
}

#[test]
fn source_contains_fixed_expected_hash() {
    assert!(SOURCE.contains(FIXED_KEY_HASH));
    assert_eq!(FIXED_KEY_HASH.len(), 64);
}

#[test]
fn fixed_hash_is_sha256_of_test_key_one_only() {
    // Test key 1 (x-only generator point) hashes to the fixed literal; keys 2..8 do not.
    assert_eq!(common::pubkey_hash(1).trim_start_matches("0x"), FIXED_KEY_HASH);
    for i in 2..=8 {
        assert_ne!(common::pubkey_hash(i).trim_start_matches("0x"), FIXED_KEY_HASH);
    }
}

// Acceptance

#[test]
fn key_one_with_valid_signature_accepts() {
    spend("@PK1", "@SIG1").accepts();
}

#[test]
fn accepted_spend_is_not_restricted_by_unrelated_fields() {
    spend("@PK1", "@SIG1").tx(Tx::locktime(5)).accepts();
    spend("@PK1", "@SIG1").tx(Tx::sequence(0)).accepts();
    spend("@PK1", "@SIG1").tx(Tx { version: 1, ..Default::default() }).accepts();
    spend("@PK1", "@SIG1")
        .tx(Tx { outputs: vec![Output::fee(100_000)], ..Default::default() })
        .accepts();
}

// The signature covers the executed transaction's fields (sig_all_hash).

#[test]
fn signature_covers_outputs() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    spend("@PK1", "@SIG1").signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn signature_covers_inputs() {
    let more = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    spend("@PK1", "@SIG1").signed_tx(Tx::default()).tx(more).rejects();
}

#[test]
fn signature_covers_locktime() {
    spend("@PK1", "@SIG1").signed_tx(Tx::default()).tx(Tx::locktime(5)).rejects();
}

#[test]
fn signature_covers_sequence() {
    spend("@PK1", "@SIG1").signed_tx(Tx::default()).tx(Tx::sequence(0)).rejects();
}

#[test]
fn signature_covers_version() {
    let v1 = Tx { version: 1, ..Default::default() };
    spend("@PK1", "@SIG1").signed_tx(Tx::default()).tx(v1).rejects();
}

// Rejections

#[test]
fn valid_signature_from_key_not_matching_hash_rejects() {
    // PK2 signs validly, but its hash is not the fixed expected hash.
    spend("@PK2", "@SIG2").rejects();
}

#[test]
fn expected_key_with_other_keys_signature_rejects() {
    spend("@PK1", "@SIG2").rejects();
}

#[test]
fn invalid_signature_rejects() {
    spend("@PK1", "@INVALID").rejects();
}

#[test]
fn signature_over_other_digest_rejects() {
    spend("@PK1", "@MSG1")
        .message(|_| common::sha256(b"not the sig_all_hash digest"))
        .rejects();
}

#[test]
fn zero_key_rejects() {
    let zero = format!("0x{}", "00".repeat(32));
    spend(&zero, "@SIG1").rejects();
}

#[test]
fn missing_signature_is_not_accepted() {
    let failure = Spend::new(SOURCE)
        .witness("PUBLIC_KEY", "@PK1")
        .run()
        .expect_err("spend without SIGNATURE must not succeed");
    assert_eq!(failure.stage, "satisfaction", "unexpected failure: {failure:?}");
}
