mod common;
use common::{Output, Spend, Tx, pubkey, pubkey_hash, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Hash literal fixed by the request.
const H: &str = "66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925";
/// Recipient A and sender B, as fixed by the request.
const A: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const B: &str = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
/// A 32-byte preimage that is the SHA256 target: 32 zero bytes (verified by `literals_match`).
const PREIMAGE: &str = "0x0000000000000000000000000000000000000000000000000000000000000000";
const WRONG_PREIMAGE: &str = "0x0000000000000000000000000000000000000000000000000000000000000001";

fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
}

fn complete(sig: &str) -> String {
    format!("Left(({PREIMAGE}, {sig}))")
}

fn cancel(sig: &str) -> String {
    format!("Right({sig})")
}

#[test]
fn literals_match() {
    // Keys: test secret 1 is A, test secret 2 is B.
    assert_eq!(pubkey(1), format!("0x{A}"));
    assert_eq!(pubkey(2), format!("0x{B}"));
    // The fixed hash is SHA256 of the 32 zero bytes used as the preimage.
    assert_eq!(hex::encode(sha256(&[0u8; 32])), H);
    let _ = pubkey_hash(1);
}

// ---- Completion: preimage + recipient A signature, no time restriction ----

#[test]
fn completion_accepts_with_recipient_signature() {
    spend().witness("PATH", &complete("@SIG1")).accepts();
}

#[test]
fn completion_accepts_with_any_locktime_and_sequence() {
    // No time cutoff: final and non-final sequences, zero and large locktimes all pass.
    spend().witness("PATH", &complete("@SIG1")).tx(Tx::locktime(0)).accepts();
    spend().witness("PATH", &complete("@SIG1")).tx(Tx::locktime(999)).accepts();
    spend().witness("PATH", &complete("@SIG1")).tx(Tx::locktime(1_000_000)).accepts();
    let final_seq = Tx::sequence(0xffff_ffff);
    spend().witness("PATH", &complete("@SIG1")).tx(final_seq).accepts();
}

#[test]
fn completion_rejects_wrong_preimage() {
    let bad = format!("Left(({WRONG_PREIMAGE}, @SIG1))");
    spend().witness("PATH", &bad).rejects();
}

#[test]
fn completion_rejects_sender_signature() {
    spend().witness("PATH", &complete("@SIG2")).rejects();
}

#[test]
fn completion_rejects_invalid_signature() {
    spend().witness("PATH", &complete("@INVALID")).rejects();
}

#[test]
fn completion_signature_covers_outputs() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    spend().witness("PATH", &complete("@SIG1")).signed_tx(Tx::default()).tx(changed).rejects();
}

// ---- Cancellation: sender B signature + effective lock height >= 1000 ----

#[test]
fn cancellation_accepts_at_height_boundary() {
    spend().witness("PATH", &cancel("@SIG2")).tx(Tx::locktime(1000)).accepts();
}

#[test]
fn cancellation_accepts_above_height_boundary() {
    spend().witness("PATH", &cancel("@SIG2")).tx(Tx::locktime(1001)).accepts();
    spend().witness("PATH", &cancel("@SIG2")).tx(Tx::locktime(499_999_999)).accepts();
}

#[test]
fn cancellation_rejects_below_height_boundary() {
    spend().witness("PATH", &cancel("@SIG2")).tx(Tx::locktime(999)).rejects();
}

#[test]
fn cancellation_rejects_zero_height() {
    spend().witness("PATH", &cancel("@SIG2")).tx(Tx::locktime(0)).rejects();
}

#[test]
fn cancellation_rejects_height_with_only_final_sequences() {
    // Effective lock height is zero when every input sequence is final.
    let final_only = Tx { locktime: 1000, ..Tx::sequence(0xffff_ffff) };
    spend().witness("PATH", &cancel("@SIG2")).tx(final_only).rejects();
}

#[test]
fn cancellation_rejects_time_locktime() {
    // A raw locktime at or above 500000000 is a time lock, so the effective height is zero.
    spend().witness("PATH", &cancel("@SIG2")).tx(Tx::locktime(500_000_000)).rejects();
}

#[test]
fn cancellation_rejects_recipient_signature() {
    spend().witness("PATH", &cancel("@SIG1")).tx(Tx::locktime(1000)).rejects();
}

#[test]
fn cancellation_rejects_invalid_signature() {
    spend().witness("PATH", &cancel("@INVALID")).tx(Tx::locktime(1000)).rejects();
}

#[test]
fn cancellation_signature_covers_outputs() {
    let changed = Tx {
        locktime: 1000,
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    spend()
        .witness("PATH", &cancel("@SIG2"))
        .signed_tx(Tx::locktime(1000))
        .tx(changed)
        .rejects();
}

#[test]
fn literal_b_is_used_for_cancellation() {
    // B literal must match the key of test secret 2: a secret-1 signature is rejected above,
    // and this confirms the secret-2 signature is accepted at the same height.
    assert_eq!(pubkey(2), format!("0x{B}"));
    spend().witness("PATH", &cancel("@SIG2")).tx(Tx::locktime(1000)).accepts();
}
