mod common;
use common::{evaluate, Failure, Tx};
use simplex::simplicityhl::elements::hashes::sha256;

const SOURCE: &str = include_str!("../simf/contract.simf");

// Requested deployment literals (recipient A, sender B, target hash).
const LITERAL_RECIPIENT_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const LITERAL_SENDER_B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const LITERAL_HASH: &str = "0x66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925";

/// Test preimage (32 bytes of 0xab). Its SHA-256 is the HASH parameter of the fixture instance.
fn preimage() -> String {
    format!("0x{}", "ab".repeat(32))
}

/// A 32-byte value that is not the test preimage.
fn wrong_preimage() -> String {
    format!("0x{}", "cd".repeat(32))
}

/// SHA-256 of the 32-byte test preimage, computed on the fly.
fn test_hash() -> String {
    let bytes = hex::decode("ab".repeat(32)).unwrap();
    format!("0x{}", sha256::Hash::hash(&bytes))
}

fn completion(pre: &str, sig: &str) -> String {
    format!("Left(({pre}, {sig}))")
}

fn cancellation(sig: &str) -> String {
    format!("Right({sig})")
}

fn run(params: &[(&str, &str)], witness: &str, tx: Tx) -> Result<(), Failure> {
    evaluate(SOURCE, params, &[("SPEND_PATH", witness)], tx)
}

/// Fixture instance: recipient = fixture key 1 (@PK1), sender = fixture key 2 (@PK2).
fn fixture_params(hash: &str) -> Vec<(&str, &str)> {
    vec![("RECIPIENT", "@PK1"), ("SENDER", "@PK2"), ("HASH", hash)]
}

fn accepted(result: Result<(), Failure>) {
    if let Err(e) = result {
        panic!("expected acceptance, got {e:?}");
    }
}

fn rejected(result: Result<(), Failure>) {
    match result {
        Ok(()) => panic!("expected rejection, but the spend was accepted"),
        Err(e) => assert_eq!(e.stage, "execution", "unexpected failure stage: {e:?}"),
    }
}

// ---------- Completion branch (recipient preimage + signature, no time cutoff) ----------

#[test]
fn completion_accepts_matching_preimage_and_recipient_signature() {
    let hash = test_hash();
    accepted(run(&fixture_params(&hash), &completion(&preimage(), "@SIG1"), Tx::default()));
}

#[test]
fn completion_has_no_locktime_requirement() {
    let hash = test_hash();
    // Final sequence disables effective locktime entirely.
    let final_seq = Tx { sequence: 0xffffffff, ..Tx::default() };
    accepted(run(&fixture_params(&hash), &completion(&preimage(), "@SIG1"), final_seq));
    // Time-based locktime with a non-final sequence is also accepted.
    let time_lock = Tx { locktime: 500_000_000, ..Tx::default() };
    accepted(run(&fixture_params(&hash), &completion(&preimage(), "@SIG1"), time_lock));
}

#[test]
fn completion_rejects_wrong_preimage() {
    let hash = test_hash();
    rejected(run(&fixture_params(&hash), &completion(&wrong_preimage(), "@SIG1"), Tx::default()));
}

#[test]
fn completion_rejects_sender_signature() {
    let hash = test_hash();
    rejected(run(&fixture_params(&hash), &completion(&preimage(), "@SIG2"), Tx::default()));
}

#[test]
fn completion_rejects_invalid_signature() {
    let hash = test_hash();
    rejected(run(&fixture_params(&hash), &completion(&preimage(), "@INVALID"), Tx::default()));
}

#[test]
fn completion_rejects_altered_transaction() {
    let hash = test_hash();
    let altered = Tx { mutate_output_after_signing: true, ..Tx::default() };
    rejected(run(&fixture_params(&hash), &completion(&preimage(), "@SIG1"), altered));
}

// ---------- Cancellation branch (sender signature, effective lock height >= 1000) ----------

#[test]
fn cancellation_accepts_sender_signature_at_height_1000() {
    let hash = test_hash();
    let tx = Tx { locktime: 1000, ..Tx::default() };
    accepted(run(&fixture_params(&hash), &cancellation("@SIG2"), tx));
}

#[test]
fn cancellation_accepts_sender_signature_above_1000() {
    let hash = test_hash();
    let tx = Tx { locktime: 1500, ..Tx::default() };
    accepted(run(&fixture_params(&hash), &cancellation("@SIG2"), tx));
}

#[test]
fn cancellation_accepts_when_other_input_is_final() {
    let hash = test_hash();
    // Effective lock is transaction-level: one non-final input is enough.
    let tx = Tx { locktime: 1000, other_sequence: Some(0xffffffff), ..Tx::default() };
    accepted(run(&fixture_params(&hash), &cancellation("@SIG2"), tx));
}

#[test]
fn cancellation_rejects_height_999() {
    let hash = test_hash();
    let tx = Tx { locktime: 999, ..Tx::default() };
    rejected(run(&fixture_params(&hash), &cancellation("@SIG2"), tx));
}

#[test]
fn cancellation_rejects_zero_locktime() {
    let hash = test_hash();
    rejected(run(&fixture_params(&hash), &cancellation("@SIG2"), Tx::default()));
}

#[test]
fn cancellation_rejects_final_sequence_even_with_locktime() {
    let hash = test_hash();
    // All inputs final => effective lock height is zero.
    let tx = Tx { locktime: 1000, sequence: 0xffffffff, ..Tx::default() };
    rejected(run(&fixture_params(&hash), &cancellation("@SIG2"), tx));
}

#[test]
fn cancellation_rejects_time_based_locktime() {
    let hash = test_hash();
    // Time-based locktime => effective height is zero.
    let tx = Tx { locktime: 500_000_000, ..Tx::default() };
    rejected(run(&fixture_params(&hash), &cancellation("@SIG2"), tx));
}

#[test]
fn cancellation_rejects_recipient_signature() {
    let hash = test_hash();
    let tx = Tx { locktime: 1000, ..Tx::default() };
    rejected(run(&fixture_params(&hash), &cancellation("@SIG1"), tx));
}

#[test]
fn cancellation_rejects_invalid_signature() {
    let hash = test_hash();
    let tx = Tx { locktime: 1000, ..Tx::default() };
    rejected(run(&fixture_params(&hash), &cancellation("@INVALID"), tx));
}

#[test]
fn cancellation_rejects_altered_transaction() {
    let hash = test_hash();
    let tx = Tx { locktime: 1000, mutate_output_after_signing: true, ..Tx::default() };
    rejected(run(&fixture_params(&hash), &cancellation("@SIG2"), tx));
}

// ---------- Requested literal deployment (A, B, LITERAL_HASH) ----------
// Fixture key 1 is the x-only key of scalar 1 (= A) and fixture key 2 is scalar 2 (= B),
// so @SIG1/@SIG2 are valid signatures for the literal recipient/sender. The target hash
// preimage is not known, so the completion path cannot be accepted for the literal hash.

fn literal_params() -> Vec<(&'static str, &'static str)> {
    vec![
        ("RECIPIENT", LITERAL_RECIPIENT_A),
        ("SENDER", LITERAL_SENDER_B),
        ("HASH", LITERAL_HASH),
    ]
}

#[test]
fn literal_hash_differs_from_test_preimage_hash() {
    assert_ne!(LITERAL_HASH, test_hash(), "test preimage must not match the literal target");
}

#[test]
fn literal_instance_rejects_completion_with_test_preimage() {
    rejected(run(&literal_params(), &completion(&preimage(), "@SIG1"), Tx::default()));
}

#[test]
fn literal_instance_accepts_cancellation_by_sender_b_at_height_1000() {
    let tx = Tx { locktime: 1000, ..Tx::default() };
    accepted(run(&literal_params(), &cancellation("@SIG2"), tx));
}

#[test]
fn literal_instance_rejects_cancellation_by_recipient_a() {
    let tx = Tx { locktime: 1000, ..Tx::default() };
    rejected(run(&literal_params(), &cancellation("@SIG1"), tx));
}

#[test]
fn literal_instance_rejects_cancellation_below_height() {
    rejected(run(&literal_params(), &cancellation("@SIG2"), Tx::default()));
}

#[test]
fn literal_instance_rejects_completion_with_recipient_key_but_wrong_preimage() {
    // Recipient A's signature is valid here, so only the hash check rejects this spend.
    rejected(run(&literal_params(), &completion(&wrong_preimage(), "@SIG1"), Tx::default()));
}
