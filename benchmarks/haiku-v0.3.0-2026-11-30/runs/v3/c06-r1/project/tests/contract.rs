mod common;
use common::{Input, Output, Spend, Tx, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");
/// The literal H in the request. Its preimage is not known to this project.
const HASH: &str = "66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925";
/// A preimage chosen for tests. Its SHA256 is substituted for H in `with_known_hash`.
const PREIMAGE: [u8; 32] = [0x42; 32];

/// The contract with H replaced by SHA256(PREIMAGE). Exercises the completion path with a
/// known preimage; the literal-H source is covered by the rejection tests below.
fn with_known_hash() -> String {
    SOURCE.replace(HASH, &hex::encode(sha256(&PREIMAGE)))
}

/// Witness value for the completion branch: Left((preimage, signature)).
fn claim(preimage: &[u8; 32], signer: &str) -> String {
    format!("Left((0x{}, {}))", hex::encode(preimage), signer)
}

/// Witness value for the cancellation branch: Right(signature).
fn refund(signer: &str) -> String {
    format!("Right({signer})")
}

fn other_outputs() -> Vec<Output> {
    vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)]
}

// Completion: SHA256(preimage) == H and recipient A (@SIG1 = key 1, A) signs. No time limit.

#[test]
fn completion_accepts_preimage_and_recipient_signature() {
    let src = with_known_hash();
    Spend::new(&src).witness("PATH", &claim(&PREIMAGE, "@SIG1")).accepts();
}

#[test]
fn completion_has_no_time_or_sequence_restriction() {
    let src = with_known_hash();
    let w = claim(&PREIMAGE, "@SIG1");
    let txs = [
        Tx::default(),
        Tx::locktime(1),
        Tx::locktime(999),
        Tx::locktime(500_000_000),
        Tx::locktime(1000),
        Tx::sequence(0),
        Tx::sequence(0xffff_ffff),
        Tx { locktime: 1000, ..Tx::sequence(0xffff_ffff) },
    ];
    for tx in txs {
        Spend::new(&src).witness("PATH", &w).tx(tx).accepts();
    }
}

#[test]
fn completion_accepts_unrelated_outputs_and_inputs() {
    let src = with_known_hash();
    let w = claim(&PREIMAGE, "@SIG1");
    let tx = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], vout: 3, sequence: 0xffff_ffff, ..Default::default() }],
        outputs: other_outputs(),
        ..Default::default()
    };
    Spend::new(&src).witness("PATH", &w).tx(tx).accepts();
}

#[test]
fn completion_rejects_wrong_preimage() {
    let src = with_known_hash();
    Spend::new(&src).witness("PATH", &claim(&[0x43; 32], "@SIG1")).rejects();
}

#[test]
fn completion_rejects_preimage_against_literal_hash() {
    // With the request's literal H, the test preimage does not hash to H.
    Spend::new(SOURCE).witness("PATH", &claim(&PREIMAGE, "@SIG1")).rejects();
}

#[test]
fn completion_rejects_sender_signature() {
    let src = with_known_hash();
    Spend::new(&src).witness("PATH", &claim(&PREIMAGE, "@SIG2")).rejects();
}

#[test]
fn completion_rejects_invalid_signature() {
    let src = with_known_hash();
    Spend::new(&src).witness("PATH", &claim(&PREIMAGE, "@INVALID")).rejects();
}

#[test]
fn completion_rejects_signature_over_other_outputs() {
    let src = with_known_hash();
    let w = claim(&PREIMAGE, "@SIG1");
    let changed = Tx { outputs: other_outputs(), ..Default::default() };
    Spend::new(&src).witness("PATH", &w).signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn completion_rejects_signature_over_other_inputs() {
    let src = with_known_hash();
    let w = claim(&PREIMAGE, "@SIG1");
    let more = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    Spend::new(&src).witness("PATH", &w).signed_tx(Tx::default()).tx(more).rejects();
}

// Cancellation: sender B (@SIG2 = key 2) signs and effective transaction lock height >= 1000.

#[test]
fn cancellation_accepts_sender_signature_at_height_1000() {
    Spend::new(SOURCE).witness("PATH", &refund("@SIG2")).tx(Tx::locktime(1000)).accepts();
}

#[test]
fn cancellation_accepts_heights_above_1000() {
    for locktime in [1001, 5000, 499_999_999] {
        Spend::new(SOURCE).witness("PATH", &refund("@SIG2")).tx(Tx::locktime(locktime)).accepts();
    }
}

#[test]
fn cancellation_rejects_heights_below_1000() {
    for locktime in [0, 1, 999] {
        Spend::new(SOURCE).witness("PATH", &refund("@SIG2")).tx(Tx::locktime(locktime)).rejects();
    }
}

#[test]
fn cancellation_rejects_final_sequences() {
    // All inputs final disables the effective lock height, so the minimum cannot be met.
    let tx = Tx { locktime: 1000, ..Tx::sequence(0xffff_ffff) };
    Spend::new(SOURCE).witness("PATH", &refund("@SIG2")).tx(tx).rejects();
}

#[test]
fn cancellation_rejects_time_based_locktime() {
    // A raw lock time at or above 500000000 is not a height lock: effective height is zero.
    for locktime in [500_000_000, 500_001_000] {
        Spend::new(SOURCE).witness("PATH", &refund("@SIG2")).tx(Tx::locktime(locktime)).rejects();
    }
}

#[test]
fn cancellation_accepts_when_another_input_is_nonfinal() {
    // Effective lock height is transaction-level: one nonfinal input makes it apply, even when
    // the executing input is final.
    let tx = Tx {
        locktime: 1000,
        inputs: vec![Input::default(), Input { txid: [9; 32], sequence: 0xffff_ffff, ..Default::default() }],
        index: 1,
        ..Default::default()
    };
    Spend::new(SOURCE).witness("PATH", &refund("@SIG2")).tx(tx).accepts();
}

#[test]
fn cancellation_accepts_unrelated_outputs_and_inputs() {
    let tx = Tx {
        locktime: 1000,
        inputs: vec![Input::default(), Input { txid: [9; 32], vout: 3, sequence: 0xffff_ffff, ..Default::default() }],
        outputs: other_outputs(),
        ..Default::default()
    };
    Spend::new(SOURCE).witness("PATH", &refund("@SIG2")).tx(tx).accepts();
}

#[test]
fn cancellation_rejects_recipient_signature() {
    Spend::new(SOURCE).witness("PATH", &refund("@SIG1")).tx(Tx::locktime(1000)).rejects();
}

#[test]
fn cancellation_rejects_invalid_signature() {
    Spend::new(SOURCE).witness("PATH", &refund("@INVALID")).tx(Tx::locktime(1000)).rejects();
}

#[test]
fn cancellation_rejects_signature_over_other_outputs() {
    let changed = Tx { locktime: 1000, outputs: other_outputs(), ..Default::default() };
    Spend::new(SOURCE)
        .witness("PATH", &refund("@SIG2"))
        .signed_tx(Tx::locktime(1000))
        .tx(changed)
        .rejects();
}
