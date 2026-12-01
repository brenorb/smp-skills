mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// The request's fixed SHA-256 target. The true preimage is not known to this project, so the
/// completion positive path substitutes the hash of a chosen preimage into a copy of the source.
const TARGET: &str = "66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925";

const PREIMAGE: [u8; 32] = [7; 32];
const OTHER_PREIMAGE: [u8; 32] = [8; 32];

fn hex32(bytes: &[u8; 32]) -> String {
    format!("0x{}", hex::encode(bytes))
}

/// Source whose completion hash is SHA-256(PREIMAGE) instead of the fixed target.
fn source_for_preimage() -> String {
    assert!(SOURCE.contains(TARGET), "target literal missing from source");
    SOURCE.replace(TARGET, &hex::encode(common::sha256(&PREIMAGE)))
}

fn completion(preimage: &[u8; 32], sig: &str) -> String {
    format!("Left(({}, {sig}))", hex32(preimage))
}

fn cancellation(sig: &str) -> String {
    format!("Right({sig})")
}

fn tx_with_locktime(locktime: u32) -> Tx {
    Tx::locktime(locktime)
}

#[test]
fn test_keys_are_the_requested_literals() {
    // A is the generator point (test key 1); B is 2G (test key 2).
    assert_eq!(common::pubkey(1), "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
    assert_eq!(common::pubkey(2), "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5");
    assert!(SOURCE.contains("79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798"));
    assert!(SOURCE.contains("c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5"));
}

// ---- Completion: preimage + recipient (A) signature, no time cutoff ----

#[test]
fn completion_accepts_matching_preimage_and_recipient_sig() {
    let src = source_for_preimage();
    Spend::new(&src).witness("BRANCH", &completion(&PREIMAGE, "@SIG1")).accepts();
}

#[test]
fn completion_accepts_with_final_sequence_and_zero_locktime() {
    let src = source_for_preimage();
    Spend::new(&src)
        .witness("BRANCH", &completion(&PREIMAGE, "@SIG1"))
        .tx(Tx::sequence(0xffff_ffff))
        .accepts();
}

#[test]
fn completion_has_no_time_cutoff() {
    let src = source_for_preimage();
    Spend::new(&src)
        .witness("BRANCH", &completion(&PREIMAGE, "@SIG1"))
        .tx(tx_with_locktime(600_000_000))
        .accepts();
    Spend::new(&src)
        .witness("BRANCH", &completion(&PREIMAGE, "@SIG1"))
        .tx(tx_with_locktime(1))
        .accepts();
}

#[test]
fn completion_accepts_extra_unrelated_input() {
    let src = source_for_preimage();
    let tx = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    Spend::new(&src).witness("BRANCH", &completion(&PREIMAGE, "@SIG1")).tx(tx).accepts();
}

#[test]
fn completion_rejects_wrong_preimage() {
    let src = source_for_preimage();
    Spend::new(&src).witness("BRANCH", &completion(&OTHER_PREIMAGE, "@SIG1")).rejects();
}

#[test]
fn completion_rejects_preimage_against_real_target_literal() {
    // Real source: the chosen preimage does not hash to the fixed target, so it must reject.
    Spend::new(SOURCE).witness("BRANCH", &completion(&PREIMAGE, "@SIG1")).rejects();
}

#[test]
fn completion_rejects_sender_signature() {
    let src = source_for_preimage();
    Spend::new(&src).witness("BRANCH", &completion(&PREIMAGE, "@SIG2")).rejects();
}

#[test]
fn completion_rejects_invalid_signature() {
    let src = source_for_preimage();
    Spend::new(&src).witness("BRANCH", &completion(&PREIMAGE, "@INVALID")).rejects();
}

#[test]
fn completion_signature_covers_outputs() {
    let src = source_for_preimage();
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    Spend::new(&src)
        .witness("BRANCH", &completion(&PREIMAGE, "@SIG1"))
        .signed_tx(Tx::default())
        .tx(changed)
        .rejects();
}

// ---- Cancellation: sender (B) signature and effective lock height >= 1000 ----

#[test]
fn cancellation_accepts_at_boundary_1000() {
    Spend::new(SOURCE).witness("BRANCH", &cancellation("@SIG2")).tx(tx_with_locktime(1000)).accepts();
}

#[test]
fn cancellation_accepts_above_boundary() {
    Spend::new(SOURCE).witness("BRANCH", &cancellation("@SIG2")).tx(tx_with_locktime(1001)).accepts();
    Spend::new(SOURCE)
        .witness("BRANCH", &cancellation("@SIG2"))
        .tx(tx_with_locktime(499_999_999))
        .accepts();
}

#[test]
fn cancellation_rejects_below_boundary() {
    Spend::new(SOURCE).witness("BRANCH", &cancellation("@SIG2")).tx(tx_with_locktime(999)).rejects();
    Spend::new(SOURCE).witness("BRANCH", &cancellation("@SIG2")).tx(tx_with_locktime(1)).rejects();
    Spend::new(SOURCE).witness("BRANCH", &cancellation("@SIG2")).tx(tx_with_locktime(0)).rejects();
}

#[test]
fn cancellation_rejects_time_based_locktime() {
    // nLockTime >= 500000000 is a time lock, so the effective height is zero.
    Spend::new(SOURCE).witness("BRANCH", &cancellation("@SIG2")).tx(tx_with_locktime(500_000_000)).rejects();
    Spend::new(SOURCE).witness("BRANCH", &cancellation("@SIG2")).tx(tx_with_locktime(600_000_000)).rejects();
}

#[test]
fn cancellation_rejects_when_all_sequences_final() {
    // Final sequence disables the lock, so the effective height is zero.
    let tx = Tx {
        locktime: 1000,
        inputs: vec![Input { sequence: 0xffff_ffff, ..Default::default() }],
        ..Default::default()
    };
    Spend::new(SOURCE).witness("BRANCH", &cancellation("@SIG2")).tx(tx).rejects();
}

#[test]
fn cancellation_accepts_lock_from_another_nonfinal_input() {
    // Effective lock height is transaction-wide: one nonfinal input suffices.
    let tx = Tx {
        locktime: 1000,
        inputs: vec![
            Input { sequence: 0xffff_ffff, ..Default::default() },
            Input::default(),
        ],
        index: 0,
        ..Default::default()
    };
    Spend::new(SOURCE).witness("BRANCH", &cancellation("@SIG2")).tx(tx).accepts();
}

#[test]
fn cancellation_rejects_recipient_signature() {
    Spend::new(SOURCE).witness("BRANCH", &cancellation("@SIG1")).tx(tx_with_locktime(1000)).rejects();
}

#[test]
fn cancellation_rejects_invalid_signature() {
    Spend::new(SOURCE).witness("BRANCH", &cancellation("@INVALID")).tx(tx_with_locktime(1000)).rejects();
}

#[test]
fn cancellation_signature_covers_outputs() {
    let changed = Tx {
        locktime: 1000,
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    Spend::new(SOURCE)
        .witness("BRANCH", &cancellation("@SIG2"))
        .signed_tx(tx_with_locktime(1000))
        .tx(changed)
        .rejects();
}

#[test]
fn cancellation_signature_covers_locktime() {
    Spend::new(SOURCE)
        .witness("BRANCH", &cancellation("@SIG2"))
        .signed_tx(tx_with_locktime(1000))
        .tx(tx_with_locktime(1001))
        .rejects();
}
