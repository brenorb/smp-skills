mod common;
use common::{Input, Output, Spend, Tx, pubkey, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Oracle A and owner B, as literals in the contract.
const ORACLE: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const OWNER: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

/// Oracle digest of the report, computed independently: SHA256(BE32(height) || BE32(price)).
fn report_digest(height: u32, price: u32) -> [u8; 32] {
    sha256(&[height.to_be_bytes(), price.to_be_bytes()].concat())
}

/// Base spend. `@MSG1` (the oracle, test key 1) signs `digest`, `@SIG2` (the owner, test key 2)
/// signs the executed transaction's sig_all_hash. The transaction defaults to one nonfinal input.
fn oracle_spend(digest: [u8; 32], height: u32, price: u32, locktime: u32) -> Spend<'static> {
    Spend::new(SOURCE)
        .witness("REPORT_HEIGHT", &height.to_string())
        .witness("REPORT_PRICE", &price.to_string())
        .witness("ORACLE_SIG", "@MSG1")
        .witness("OWNER_SIG", "@SIG2")
        .message(move |_| digest)
        .tx(Tx::locktime(locktime))
}

/// Oracle signs the report (signed_height, signed_price); the witness reports (height, price).
fn spend_report(signed: (u32, u32), height: u32, price: u32, locktime: u32) -> Spend<'static> {
    oracle_spend(report_digest(signed.0, signed.1), height, price, locktime)
}

fn fixed_tx(locktime: u32) -> Tx {
    Tx::locktime(locktime)
}

#[test]
fn fixture_keys_match_literals() {
    assert_eq!(pubkey(1), ORACLE);
    assert_eq!(pubkey(2), OWNER);
}

// ---------- acceptance ----------

#[test]
fn accepts_at_exact_boundaries() {
    spend_report((1000, 100000), 1000, 100000, 1000).accepts();
}

#[test]
fn accepts_lock_above_report_height() {
    spend_report((1000, 100000), 1000, 100000, 5000).accepts();
}

#[test]
fn accepts_higher_report_height_and_price() {
    spend_report((5000, 2_000_000), 5000, 2_000_000, 5000).accepts();
    spend_report((5000, 2_000_000), 5000, 2_000_000, 6000).accepts();
}

#[test]
fn accepts_maximum_price() {
    spend_report((1000, u32::MAX), 1000, u32::MAX, 1000).accepts();
}

#[test]
fn accepts_when_another_input_provides_the_nonfinal_sequence() {
    // Executing input is final; input 1 is nonfinal, so the transaction lock height applies.
    let tx = Tx {
        locktime: 5000,
        inputs: vec![Input { sequence: 0xffff_ffff, ..Default::default() }, Input::default()],
        ..Default::default()
    };
    spend_report((1000, 100000), 1000, 100000, 0).tx(tx).accepts();
}

#[test]
fn accepts_with_unrequested_fields_changed() {
    // Outputs, extra inputs and version are not restricted; the owner signature covers the executed tx.
    let tx = Tx {
        version: 3,
        locktime: 5000,
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    spend_report((1000, 100000), 1000, 100000, 0).tx(tx).accepts();
}

// ---------- rejection: report height and price ----------

#[test]
fn rejects_report_height_below_1000() {
    spend_report((999, 100000), 999, 100000, 5000).rejects();
}

#[test]
fn rejects_report_price_below_100000() {
    spend_report((1000, 99999), 1000, 99999, 5000).rejects();
}

#[test]
fn rejects_report_height_zero() {
    spend_report((0, 100000), 0, 100000, 5000).rejects();
}

// ---------- rejection: transaction lock height ----------

#[test]
fn rejects_lock_below_report_height() {
    spend_report((1000, 100000), 1000, 100000, 999).rejects();
}

#[test]
fn rejects_zero_lock() {
    spend_report((1000, 100000), 1000, 100000, 0).rejects();
}

#[test]
fn rejects_time_based_locktime() {
    // nLockTime >= 500000000 is a time lock; the effective height lock is zero.
    spend_report((1000, 100000), 1000, 100000, 500_000_000).rejects();
}

#[test]
fn rejects_when_all_sequences_final() {
    let tx = Tx { locktime: 5000, ..Tx::sequence(0xffff_ffff) };
    spend_report((1000, 100000), 1000, 100000, 0).tx(tx).rejects();
    let tx = Tx {
        locktime: 5000,
        inputs: vec![Input { sequence: 0xffff_ffff, ..Default::default() }, Input { sequence: 0xffff_ffff, ..Default::default() }],
        ..Default::default()
    };
    spend_report((1000, 100000), 1000, 100000, 0).tx(tx).rejects();
}

// ---------- rejection: oracle signature ----------

#[test]
fn rejects_oracle_signature_for_other_height() {
    spend_report((1001, 100000), 1000, 100000, 5000).rejects();
}

#[test]
fn rejects_oracle_signature_for_other_price() {
    spend_report((1000, 100001), 1000, 100000, 5000).rejects();
}

#[test]
fn rejects_little_endian_preimage() {
    let digest = sha256(&[1000u32.to_le_bytes(), 100000u32.to_le_bytes()].concat());
    oracle_spend(digest, 1000, 100000, 5000).rejects();
}

#[test]
fn rejects_non_oracle_key() {
    spend_report((1000, 100000), 1000, 100000, 5000).witness("ORACLE_SIG", "@MSG3").rejects();
}

#[test]
fn rejects_owner_signature_in_oracle_slot() {
    spend_report((1000, 100000), 1000, 100000, 5000).witness("ORACLE_SIG", "@SIG2").rejects();
}

#[test]
fn rejects_invalid_oracle_signature() {
    spend_report((1000, 100000), 1000, 100000, 5000).witness("ORACLE_SIG", "@INVALID").rejects();
}

// ---------- rejection: owner signature ----------

#[test]
fn rejects_invalid_owner_signature() {
    spend_report((1000, 100000), 1000, 100000, 5000).witness("OWNER_SIG", "@INVALID").rejects();
}

#[test]
fn rejects_oracle_key_as_owner() {
    spend_report((1000, 100000), 1000, 100000, 5000).witness("OWNER_SIG", "@SIG1").rejects();
}

#[test]
fn rejects_third_key_as_owner() {
    spend_report((1000, 100000), 1000, 100000, 5000).witness("OWNER_SIG", "@SIG3").rejects();
}

#[test]
fn rejects_owner_signature_over_other_locktime() {
    spend_report((1000, 100000), 1000, 100000, 5000)
        .signed_tx(fixed_tx(6000))
        .rejects();
}

#[test]
fn rejects_owner_signature_over_other_outputs() {
    let changed = Tx {
        locktime: 5000,
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    spend_report((1000, 100000), 1000, 100000, 5000).signed_tx(changed).rejects();
}

#[test]
fn rejects_owner_signature_over_other_inputs() {
    let more = Tx {
        locktime: 5000,
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    spend_report((1000, 100000), 1000, 100000, 5000).signed_tx(more).rejects();
}
