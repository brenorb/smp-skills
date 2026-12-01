mod common;

use common::{evaluate, Failure, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Deployment keys: A = recipient, B = sender (literal x-only keys).
const RECIPIENT_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const SENDER_B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const HASH_HEX: &str = "66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925";

const ZERO_PREIMAGE: &str = "0x0000000000000000000000000000000000000000000000000000000000000000";
const OTHER_PREIMAGE: &str = "0x0000000000000000000000000000000000000000000000000000000000000001";

// Fixture keys: @PK1/@SIG1 is secret 1 (= A), @PK2/@SIG2 is secret 2 (= B).
// The acceptance tests below use the literal A/B as deployment parameters, so
// a successful verification proves the fixture key matches the literal.

fn params() -> [(&'static str, &'static str); 2] {
    [("RECIPIENT", RECIPIENT_A), ("SENDER", SENDER_B)]
}

fn completion(preimage: &str, sig: &str) -> String {
    format!("Left(({preimage}, {sig}))")
}

fn cancellation(sig: &str) -> String {
    format!("Right({sig})")
}

fn run(path: &str, tx: Tx) -> Result<(), Failure> {
    evaluate(SOURCE, &params(), &[("PATH", path)], tx)
}

fn assert_accepted(path: &str, tx: Tx) {
    if let Err(e) = run(path, tx) {
        panic!("expected acceptance for {path} with {tx:?}, got {e:?}");
    }
}

fn assert_rejected(path: &str, tx: Tx) {
    let e = run(path, tx).expect_err("expected rejection");
    assert_eq!(e.stage, "execution", "unexpected failure stage: {e:?}");
}

fn height_tx(locktime: u32) -> Tx {
    Tx {
        locktime,
        ..Tx::default()
    }
}

#[test]
fn literal_hash_is_sha256_of_32_zero_bytes() {
    use simplex::simplicityhl::elements::hashes::{Hash, sha256};
    let digest = sha256::Hash::hash(&[0u8; 32]);
    assert_eq!(format!("{digest}"), HASH_HEX);
    let other = sha256::Hash::hash(&[1u8; 0x20]);
    assert_ne!(format!("{other}"), HASH_HEX);
}

// ---- Completion (Left): preimage + recipient signature, no time cutoff ----

#[test]
fn completion_accepts_matching_preimage_with_recipient_sig() {
    assert_accepted(&completion(ZERO_PREIMAGE, "@SIG1"), Tx::default());
}

#[test]
fn completion_accepts_with_no_locktime() {
    assert_accepted(&completion(ZERO_PREIMAGE, "@SIG1"), height_tx(0));
}

#[test]
fn completion_has_no_time_cutoff_for_large_height_locktime() {
    assert_accepted(&completion(ZERO_PREIMAGE, "@SIG1"), height_tx(499_999_999));
}

#[test]
fn completion_accepts_with_time_locktime() {
    assert_accepted(&completion(ZERO_PREIMAGE, "@SIG1"), height_tx(500_000_000));
}

#[test]
fn completion_rejects_wrong_preimage() {
    assert_rejected(&completion(OTHER_PREIMAGE, "@SIG1"), Tx::default());
}

#[test]
fn completion_rejects_sender_signature() {
    assert_rejected(&completion(ZERO_PREIMAGE, "@SIG2"), Tx::default());
}

#[test]
fn completion_rejects_invalid_signature() {
    assert_rejected(&completion(ZERO_PREIMAGE, "@INVALID"), Tx::default());
}

#[test]
fn completion_rejects_altered_transaction() {
    assert_rejected(
        &completion(ZERO_PREIMAGE, "@SIG1"),
        Tx {
            mutate_output_after_signing: true,
            ..Tx::default()
        },
    );
}

// ---- Cancellation (Right): sender signature + effective height >= 1000 ----

#[test]
fn cancellation_accepts_sender_sig_at_exact_height_1000() {
    assert_accepted(&cancellation("@SIG2"), height_tx(1000));
}

#[test]
fn cancellation_accepts_sender_sig_above_1000() {
    assert_accepted(&cancellation("@SIG2"), height_tx(5000));
}

#[test]
fn cancellation_rejects_height_999() {
    assert_rejected(&cancellation("@SIG2"), height_tx(999));
}

#[test]
fn cancellation_rejects_no_locktime() {
    assert_rejected(&cancellation("@SIG2"), height_tx(0));
}

#[test]
fn cancellation_rejects_time_based_locktime() {
    // Raw locktime >= 500000000 is a time lock: effective height is zero.
    assert_rejected(&cancellation("@SIG2"), height_tx(500_000_000));
}

#[test]
fn cancellation_rejects_final_sequence_even_with_height_locktime() {
    // All sequences final: effective lock values are zero.
    assert_rejected(
        &cancellation("@SIG2"),
        Tx {
            locktime: 1000,
            sequence: 0xffffffff,
            ..Tx::default()
        },
    );
}

#[test]
fn cancellation_rejects_recipient_signature() {
    assert_rejected(&cancellation("@SIG1"), height_tx(1000));
}

#[test]
fn cancellation_rejects_invalid_signature() {
    assert_rejected(&cancellation("@INVALID"), height_tx(1000));
}

#[test]
fn cancellation_rejects_altered_transaction() {
    assert_rejected(
        &cancellation("@SIG2"),
        Tx {
            locktime: 1000,
            mutate_output_after_signing: true,
            ..Tx::default()
        },
    );
}
