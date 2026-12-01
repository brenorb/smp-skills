mod common;

use common::{evaluate, pubkey_hash, Failure, Tx};
use simplex::simplicityhl::elements::hashes::{sha256, Hash};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Literal deployment keys from the request.
const A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798"; // recipient
const B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5"; // sender
const C: &str = "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9"; // stranger
const H: &str = "0x66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925"; // SHA-256 target

const PREIMAGE: &str = "0x0000000000000000000000000000000000000000000000000000000000000000";
const WRONG_PREIMAGE: &str = "0x0101010101010101010101010101010101010101010101010101010101010101";

fn sha256_hex(bytes: &[u8]) -> String {
    format!("0x{}", sha256::Hash::hash(bytes))
}

fn params() -> [(&'static str, &'static str); 3] {
    [("RECIPIENT", A), ("SENDER", B), ("SECRET_HASH", H)]
}

fn completion(preimage: &str, sig: &str) -> String {
    format!("Left(({preimage}, {sig}))")
}

fn cancellation(sig: &str) -> String {
    format!("Right({sig})")
}

fn run(witness: &str, tx: Tx) -> Result<(), Failure> {
    evaluate(SOURCE, &params(), &[("SPEND", witness)], tx)
}

fn assert_accepted(result: Result<(), Failure>) {
    if let Err(e) = result {
        panic!("expected acceptance, got {e:?}");
    }
}

fn assert_rejected_in_execution(result: Result<(), Failure>) {
    let e = result.expect_err("expected rejection");
    assert_eq!(e.stage, "execution", "unexpected failure stage: {e:?}");
}

fn cancel_tx(locktime: u32) -> Tx {
    Tx {
        locktime,
        ..Tx::default()
    }
}

// ---------- fixture and hash sanity ----------

#[test]
fn fixture_keys_match_request_literals() {
    // Fixture key 1 = A (recipient), key 2 = B (sender), key 3 = C (stranger).
    assert_eq!(pubkey_hash(1), sha256_hex(&hex::decode(&A[2..]).unwrap()));
    assert_eq!(pubkey_hash(2), sha256_hex(&hex::decode(&B[2..]).unwrap()));
    assert_eq!(pubkey_hash(3), sha256_hex(&hex::decode(&C[2..]).unwrap()));
}

#[test]
fn zero_preimage_hashes_to_requested_target() {
    let preimage = hex::decode(&PREIMAGE[2..]).unwrap();
    assert_eq!(sha256_hex(&preimage), H);
}

#[test]
fn wrong_preimage_hash_differs_from_target() {
    let wrong = hex::decode(&WRONG_PREIMAGE[2..]).unwrap();
    let wrong_hash = sha256_hex(&wrong);
    assert_ne!(wrong_hash, H);
}

// ---------- completion branch ----------

#[test]
fn completion_accepts_correct_preimage_and_recipient_signature() {
    assert_accepted(run(&completion(PREIMAGE, "@SIG1"), Tx::default()));
}

#[test]
fn completion_has_no_time_cutoff() {
    // Non-final sequence with a large timestamp-style locktime; completion ignores locktime.
    assert_accepted(run(
        &completion(PREIMAGE, "@SIG1"),
        Tx { locktime: 800_000_000, ..Tx::default() },
    ));
    // Final sequence disables locktime entirely; completion still succeeds.
    assert_accepted(run(
        &completion(PREIMAGE, "@SIG1"),
        Tx { sequence: 0xffffffff, ..Tx::default() },
    ));
}

#[test]
fn completion_rejects_wrong_preimage() {
    assert_rejected_in_execution(run(&completion(WRONG_PREIMAGE, "@SIG1"), Tx::default()));
}

#[test]
fn completion_rejects_sender_signature() {
    assert_rejected_in_execution(run(&completion(PREIMAGE, "@SIG2"), Tx::default()));
}

#[test]
fn completion_rejects_stranger_signature() {
    assert_rejected_in_execution(run(&completion(PREIMAGE, "@SIG3"), Tx::default()));
}

#[test]
fn completion_rejects_invalid_signature() {
    assert_rejected_in_execution(run(&completion(PREIMAGE, "@INVALID"), Tx::default()));
}

#[test]
fn completion_rejects_altered_transaction_after_signing() {
    assert_rejected_in_execution(run(
        &completion(PREIMAGE, "@SIG1"),
        Tx { mutate_output_after_signing: true, ..Tx::default() },
    ));
}

// ---------- cancellation branch ----------

#[test]
fn cancellation_accepts_sender_signature_at_height_1000() {
    assert_accepted(run(&cancellation("@SIG2"), cancel_tx(1000)));
}

#[test]
fn cancellation_accepts_height_above_1000() {
    assert_accepted(run(&cancellation("@SIG2"), cancel_tx(1001)));
    assert_accepted(run(&cancellation("@SIG2"), cancel_tx(499_999_999)));
}

#[test]
fn cancellation_rejects_height_below_1000() {
    assert_rejected_in_execution(run(&cancellation("@SIG2"), cancel_tx(999)));
    assert_rejected_in_execution(run(&cancellation("@SIG2"), cancel_tx(1)));
    assert_rejected_in_execution(run(&cancellation("@SIG2"), cancel_tx(0)));
}

#[test]
fn cancellation_rejects_time_based_locktime() {
    // 500000000 and above is a timestamp lock: effective height is zero.
    assert_rejected_in_execution(run(&cancellation("@SIG2"), cancel_tx(500_000_000)));
}

#[test]
fn cancellation_rejects_when_all_inputs_final() {
    // Effective lock height is zero when no input sequence is nonfinal.
    assert_rejected_in_execution(run(
        &cancellation("@SIG2"),
        Tx { locktime: 1000, sequence: 0xffffffff, ..Tx::default() },
    ));
}

#[test]
fn cancellation_accepts_when_another_input_is_nonfinal() {
    // Current input final, another input nonfinal: aggregate effective height is 1000.
    assert_accepted(run(
        &cancellation("@SIG2"),
        Tx { locktime: 1000, sequence: 0xffffffff, other_sequence: Some(0xfffffffe), ..Tx::default() },
    ));
}

#[test]
fn cancellation_rejects_recipient_signature() {
    assert_rejected_in_execution(run(&cancellation("@SIG1"), cancel_tx(1000)));
}

#[test]
fn cancellation_rejects_stranger_signature() {
    assert_rejected_in_execution(run(&cancellation("@SIG3"), cancel_tx(1000)));
}

#[test]
fn cancellation_rejects_invalid_signature() {
    assert_rejected_in_execution(run(&cancellation("@INVALID"), cancel_tx(1000)));
}

#[test]
fn cancellation_rejects_altered_transaction_after_signing() {
    assert_rejected_in_execution(run(
        &cancellation("@SIG2"),
        Tx { locktime: 1000, mutate_output_after_signing: true, ..Tx::default() },
    ));
}
