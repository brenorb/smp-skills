//! Execution tests for the oracle-gated vault in simf/contract.simf.
//!
//! Test key n is secret n: @PK1 = oracle A, @PK2 = owner B, @PK3 = a third key.
//! Oracle witnesses sign the report digest H(BE32(h) || BE32(p)) via `@MSGn` with
//! `message(...)`; owner witnesses sign sig_all_hash via `@SIGn`.

mod common;
use common::{Input, Output, Spend, Tx, pubkey, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// The oracle report digest, computed here independently of the contract.
fn oracle_digest(height: u32, price: u32) -> [u8; 32] {
    let mut bytes = Vec::new();
    bytes.extend(height.to_be_bytes());
    bytes.extend(price.to_be_bytes());
    sha256(&bytes)
}

/// A valid report for (height, price): the oracle signs its digest and the owner signs the
/// transaction. The executed transaction has nLockTime = height, so the lock is exactly met.
fn report(height: u32, price: u32) -> Spend<'static> {
    Spend::new(SOURCE)
        .witness("REPORT_HEIGHT", &height.to_string())
        .witness("REPORT_PRICE", &price.to_string())
        .witness("ORACLE_SIG", "@MSG1")
        .witness("OWNER_SIG", "@SIG2")
        .message(move |_| oracle_digest(height, price))
        .tx(Tx::locktime(height))
}

// ---------- fixture sanity ----------

#[test]
fn fixture_keys_match_request_literals() {
    assert_eq!(pubkey(1), "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
    assert_eq!(pubkey(2), "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5");
    assert_eq!(pubkey(3), "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9");
}

#[test]
fn missing_witness_fails_at_satisfaction() {
    let err = Spend::new(SOURCE)
        .witness("REPORT_HEIGHT", "1000")
        .run()
        .expect_err("a partial witness set must not satisfy the program");
    assert_eq!(err.stage, "satisfaction", "unexpected failure: {}", err.message);
}

// ---------- acceptance ----------

#[test]
fn accepts_at_all_minimums() {
    // height = 1000, price = 100000, tx lock height = 1000 (equal to report height).
    report(1000, 100_000).accepts();
}

#[test]
fn accepts_tx_lock_above_report_height() {
    // Equality is not required: lock height may exceed the report height.
    report(1000, 100_000).tx(Tx::locktime(1500)).accepts();
}

#[test]
fn accepts_price_above_minimum() {
    report(5000, 4_294_967_295).tx(Tx::locktime(5000)).accepts();
    report(2000, 100_001).tx(Tx::locktime(2000)).accepts();
}

#[test]
fn accepts_height_lock_at_upper_block_limit() {
    // nLockTime 499_999_999 is still a height lock (< 500_000_000).
    report(499_999_999, 100_000).tx(Tx::locktime(499_999_999)).accepts();
}

#[test]
fn accepts_when_other_outputs_change_with_fresh_owner_signature() {
    // Owner signature is over the executed tx by default, so different outputs are accepted:
    // the program does not restrict outputs beyond what sig_all_hash commits to.
    let other = Tx {
        outputs: vec![Output { amount: 1, script: vec![0x53], ..Default::default() }, Output::fee(98_999)],
        ..Tx::locktime(1000)
    };
    report(1000, 100_000).tx(other).accepts();
}

#[test]
fn accepts_when_another_input_is_final_but_executing_input_is_not() {
    // One nonfinal sequence makes the transaction's height lock effective for every input.
    let tx = Tx {
        locktime: 1000,
        inputs: vec![Input { sequence: 0xffff_ffff, ..Default::default() }, Input::default()],
        index: 0,
        ..Default::default()
    };
    report(1000, 100_000).tx(tx).accepts();
}

// ---------- height / price rejection ----------

#[test]
fn rejects_report_height_below_1000() {
    report(999, 100_000).tx(Tx::locktime(999)).rejects();
}

#[test]
fn rejects_tx_lock_below_report_height() {
    report(1000, 100_000).tx(Tx::locktime(999)).rejects();
}

#[test]
fn rejects_zero_height_lock() {
    // Default transaction: nLockTime 0, so effective lock height is 0.
    report(1000, 100_000).tx(Tx::default()).rejects();
}

#[test]
fn rejects_final_sequence_that_disables_lock() {
    let tx = Tx {
        locktime: 5000,
        inputs: vec![Input { sequence: 0xffff_ffff, ..Default::default() }],
        ..Default::default()
    };
    report(1000, 100_000).tx(tx).rejects();
}

#[test]
fn rejects_time_based_locktime_as_height() {
    // nLockTime >= 500_000_000 is a time lock, so the effective height lock is 0.
    report(1000, 100_000).tx(Tx::locktime(500_000_000)).rejects();
}

#[test]
fn rejects_price_below_100000() {
    report(1000, 99_999).rejects();
}

// ---------- oracle signature binding ----------

#[test]
fn rejects_oracle_signature_for_other_price() {
    report(1000, 100_000).witness("REPORT_PRICE", "100001").rejects();
}

#[test]
fn rejects_oracle_signature_for_other_height() {
    report(1000, 100_000).witness("REPORT_HEIGHT", "1001").tx(Tx::locktime(1001)).rejects();
}

#[test]
fn rejects_swapped_field_order_in_oracle_digest() {
    // H(BE32(price) || BE32(height)) is not the specified preimage.
    let swapped = |_: &common::Env| {
        let mut bytes = Vec::new();
        bytes.extend(100_000u32.to_be_bytes());
        bytes.extend(1000u32.to_be_bytes());
        sha256(&bytes)
    };
    report(1000, 100_000).message(swapped).rejects();
}

#[test]
fn rejects_oracle_digest_with_extra_byte() {
    // Nine preimage bytes instead of exactly eight.
    let nine = |_: &common::Env| {
        let mut bytes = Vec::new();
        bytes.extend(1000u32.to_be_bytes());
        bytes.extend(100_000u32.to_be_bytes());
        bytes.push(0);
        sha256(&bytes)
    };
    report(1000, 100_000).message(nine).rejects();
}

#[test]
fn rejects_oracle_signature_over_double_hash() {
    // The signed message must be H(preimage), not H(H(preimage)).
    let double = |_: &common::Env| sha256(&oracle_digest(1000, 100_000));
    report(1000, 100_000).message(double).rejects();
}

#[test]
fn rejects_oracle_signed_by_owner_key() {
    report(1000, 100_000).witness("ORACLE_SIG", "@MSG2").rejects();
}

#[test]
fn rejects_oracle_signed_by_third_key() {
    report(1000, 100_000).witness("ORACLE_SIG", "@MSG3").rejects();
}

#[test]
fn rejects_invalid_oracle_signature() {
    report(1000, 100_000).witness("ORACLE_SIG", "@INVALID").rejects();
}

// ---------- owner signature binding ----------

#[test]
fn rejects_owner_signature_by_oracle_key() {
    report(1000, 100_000).witness("OWNER_SIG", "@SIG1").rejects();
}

#[test]
fn rejects_owner_signature_by_third_key() {
    report(1000, 100_000).witness("OWNER_SIG", "@SIG3").rejects();
}

#[test]
fn rejects_invalid_owner_signature() {
    report(1000, 100_000).witness("OWNER_SIG", "@INVALID").rejects();
}

#[test]
fn rejects_oracle_signature_in_owner_slot() {
    // The oracle's signature is over the report digest, not sig_all_hash.
    report(1000, 100_000).witness("OWNER_SIG", "@MSG1").rejects();
}

#[test]
fn owner_signature_covers_outputs() {
    let base = Tx::locktime(1000);
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Tx::locktime(1000)
    };
    report(1000, 100_000).signed_tx(base).tx(changed).rejects();
}

#[test]
fn owner_signature_covers_inputs() {
    let base = Tx::locktime(1000);
    let more = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Tx::locktime(1000)
    };
    report(1000, 100_000).signed_tx(base).tx(more).rejects();
}

#[test]
fn owner_signature_covers_version() {
    let base = Tx::locktime(1000);
    let old = Tx { version: 1, ..Tx::locktime(1000) };
    report(1000, 100_000).signed_tx(base).tx(old).rejects();
}

#[test]
fn owner_signature_covers_locktime() {
    // Signed for lock 1000, executed with lock 1001: sig_all_hash commits to nLockTime.
    report(1000, 100_000).signed_tx(Tx::locktime(1000)).tx(Tx::locktime(1001)).rejects();
}

#[test]
fn accepts_with_multiple_outputs_and_inputs_when_signed_as_executed() {
    let tx = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        outputs: vec![Output::default(), Output { amount: 50_000, script: vec![0x54], ..Default::default() }, Output::fee(1_000)],
        index: 1,
        ..Tx::locktime(1000)
    };
    report(1000, 100_000).tx(tx).accepts();
}
