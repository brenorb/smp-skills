mod common;
use common::{Env, Input, Output, Spend, Tx, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Oracle preimage as the spec defines it: BE32(height) || BE32(price), eight bytes.
fn report(height: u32, price: u32) -> Vec<u8> {
    [height.to_be_bytes(), price.to_be_bytes()].concat()
}

/// Valid spend: oracle A signs H(report) (@MSG1 = key A, the generator point), owner B signs the
/// native sig_all_hash (@SIG2 = key B). The transaction locktime equals the report height.
fn vault(height: u32, price: u32) -> Spend<'static> {
    Spend::new(SOURCE)
        .witness("REPORT_HEIGHT", &height.to_string())
        .witness("REPORT_PRICE", &price.to_string())
        .witness("ORACLE_SIG", "@MSG1")
        .witness("OWNER_SIG", "@SIG2")
        .message(move |_: &Env| sha256(&report(height, price)))
        .tx(Tx::locktime(height))
}

// ---- acceptance ----

#[test]
fn accepts_at_minimum_boundaries() {
    vault(1000, 100_000).accepts();
}

#[test]
fn accepts_when_tx_lock_exceeds_report_height() {
    vault(1500, 250_000).tx(Tx::locktime(5000)).accepts();
}

#[test]
fn accepts_above_minimums() {
    vault(123_456, 100_001).accepts();
}

#[test]
fn accepts_maximum_price() {
    vault(1000, u32::MAX).accepts();
}

#[test]
fn accepts_changed_outputs_when_owner_signed_that_transaction() {
    let changed = Tx {
        outputs: vec![Output { amount: 5_000, ..Default::default() }, Output::fee(94_000)],
        ..Tx::locktime(1000)
    };
    vault(1000, 100_000).tx(changed.clone()).signed_tx(changed).accepts();
}

#[test]
fn accepts_extra_input_when_owner_signed_that_transaction() {
    let two = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Tx::locktime(1000)
    };
    vault(1000, 100_000).tx(two.clone()).signed_tx(two).accepts();
}

// ---- report height and transaction lock ----

#[test]
fn rejects_report_height_below_minimum() {
    vault(999, 100_000).tx(Tx::locktime(2000)).rejects();
}

#[test]
fn rejects_tx_lock_below_report_height() {
    vault(1500, 100_000).tx(Tx::locktime(1499)).rejects();
}

#[test]
fn rejects_zero_tx_lock() {
    vault(1000, 100_000).tx(Tx::default()).rejects();
}

#[test]
fn rejects_height_lock_disabled_by_final_sequence() {
    vault(1000, 100_000).tx(Tx { locktime: 5000, ..Tx::sequence(0xffff_ffff) }).rejects();
}

#[test]
fn rejects_time_based_locktime_as_height() {
    vault(1000, 100_000).tx(Tx::locktime(500_000_000)).rejects();
}

// ---- price ----

#[test]
fn rejects_price_below_minimum() {
    vault(1000, 99_999).rejects();
}

// ---- oracle signature ----

#[test]
fn rejects_oracle_signature_for_other_price() {
    vault(1000, 100_001).message(|_: &Env| sha256(&report(1000, 100_000))).rejects();
}

#[test]
fn rejects_oracle_signature_for_other_height() {
    vault(1001, 100_000).message(|_: &Env| sha256(&report(1000, 100_000))).rejects();
}

#[test]
fn rejects_little_endian_preimage() {
    vault(1000, 100_000)
        .message(|_: &Env| sha256(&[1000u32.to_le_bytes(), 100_000u32.to_le_bytes()].concat()))
        .rejects();
}

#[test]
fn rejects_oracle_signature_by_owner_key() {
    vault(1000, 100_000).witness("ORACLE_SIG", "@MSG2").rejects();
}

#[test]
fn rejects_invalid_oracle_signature() {
    vault(1000, 100_000).witness("ORACLE_SIG", "@INVALID").rejects();
}

// ---- owner signature ----

#[test]
fn rejects_owner_signature_by_oracle_key() {
    vault(1000, 100_000).witness("OWNER_SIG", "@SIG1").rejects();
}

#[test]
fn rejects_owner_signature_over_oracle_message() {
    vault(1000, 100_000).witness("OWNER_SIG", "@MSG2").rejects();
}

#[test]
fn rejects_invalid_owner_signature() {
    vault(1000, 100_000).witness("OWNER_SIG", "@INVALID").rejects();
}

#[test]
fn rejects_owner_signature_for_other_outputs() {
    let other = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Tx::locktime(1000)
    };
    vault(1000, 100_000).signed_tx(other).rejects();
}

#[test]
fn rejects_owner_signature_not_covering_extra_input() {
    let two = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Tx::locktime(1000)
    };
    vault(1000, 100_000).signed_tx(Tx::locktime(1000)).tx(two).rejects();
}
