mod common;
use common::{Input, Output, Spend, Tx, pubkey, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Oracle A and owner B as fixed in the contract source.
const ORACLE_LIT: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const OWNER_LIT: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

/// Oracle digest computed independently of the contract: SHA256(BE32(height) || BE32(price)).
fn oracle_digest(height: u32, price: u32) -> [u8; 32] {
    let preimage = [height.to_be_bytes(), price.to_be_bytes()].concat();
    assert_eq!(preimage.len(), 8);
    sha256(&preimage)
}

/// Witnesses without any oracle message. The oracle slot is signed by test key 1 (= A) and the
/// owner slot by test key 2 (= B) over the executed transaction's sig_all_hash.
fn base(height: u32, price: u32) -> Spend<'static> {
    Spend::new(SOURCE)
        .witness("REPORT_HEIGHT", &height.to_string())
        .witness("REPORT_PRICE", &price.to_string())
        .witness("ORACLE_SIG", "@MSG1")
        .witness("OWNER_SIG", "@SIG2")
}

/// A fully valid spend for a report: oracle signs the correct digest, owner signs the transaction.
fn valid(height: u32, price: u32) -> Spend<'static> {
    base(height, price).message(move |_| oracle_digest(height, price))
}

#[test]
fn test_keys_match_test_secrets() {
    assert_eq!(pubkey(1), ORACLE_LIT);
    assert_eq!(pubkey(2), OWNER_LIT);
}

#[test]
fn accepts_at_exact_boundaries() {
    // report height 1000 (minimum), price 100000 (minimum), tx lock height equal to report height.
    valid(1000, 100000).tx(Tx::locktime(1000)).accepts();
}

#[test]
fn accepts_lock_height_above_report_height() {
    // Equality of tx and report heights is not required; a larger lock height is fine.
    valid(1000, 100000).tx(Tx::locktime(5000)).accepts();
}

#[test]
fn accepts_large_height_and_price() {
    valid(499_999_999, u32::MAX).tx(Tx::locktime(499_999_999)).accepts();
}

#[test]
fn accepts_when_lock_comes_from_another_nonfinal_input() {
    // Executing input is final; a second input is nonfinal, so the transaction lock height applies.
    let tx = Tx {
        locktime: 2000,
        inputs: vec![Input { sequence: 0xffff_ffff, ..Default::default() }, Input::default()],
        ..Default::default()
    };
    valid(1000, 100000).tx(tx).accepts();
}

#[test]
fn accepts_when_unrestricted_fields_change() {
    // Version, outputs and extra outputs are not constrained by the request. The owner signature is
    // computed over the executed transaction, so it remains valid for the changed transaction.
    let tx = Tx {
        version: 1,
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Tx::locktime(2000)
    };
    valid(1000, 100000).tx(tx).accepts();
}

#[test]
fn rejects_height_below_1000() {
    // Lock is valid for the report, so only the report height check fails.
    valid(999, 100000).tx(Tx::locktime(2000)).rejects();
}

#[test]
fn rejects_zero_height_report() {
    valid(0, 100000).tx(Tx::locktime(2000)).rejects();
}

#[test]
fn rejects_lock_below_report_height() {
    valid(1500, 100000).tx(Tx::locktime(1499)).rejects();
}

#[test]
fn rejects_zero_transaction_lock() {
    valid(1000, 100000).tx(Tx::locktime(0)).rejects();
}

#[test]
fn rejects_when_all_inputs_final() {
    // Final sequences disable the effective lock, so the lower bound is zero.
    let tx = Tx { locktime: 2000, ..Tx::sequence(0xffff_ffff) };
    valid(1000, 100000).tx(tx).rejects();
}

#[test]
fn rejects_time_based_transaction_lock() {
    // nLockTime >= 500000000 is a time lock; the effective height is zero.
    valid(1000, 100000).tx(Tx::locktime(500_000_000)).rejects();
}

#[test]
fn rejects_price_below_100000() {
    valid(1000, 99999).tx(Tx::locktime(1000)).rejects();
}

#[test]
fn rejects_zero_price() {
    valid(1000, 0).tx(Tx::locktime(1000)).rejects();
}

#[test]
fn rejects_oracle_report_for_other_price() {
    // Oracle signed a different price than the witness supplies.
    base(1000, 100000)
        .message(move |_| oracle_digest(1000, 100001))
        .tx(Tx::locktime(1000))
        .rejects();
}

#[test]
fn rejects_oracle_report_for_other_height() {
    base(1000, 100000)
        .message(move |_| oracle_digest(1001, 100000))
        .tx(Tx::locktime(1000))
        .rejects();
}

#[test]
fn rejects_little_endian_message_encoding() {
    // Same numbers, little-endian: the request requires big-endian BE32 encoding.
    base(1000, 100000)
        .message(move |_| sha256(&[1000u32.to_le_bytes(), 100000u32.to_le_bytes()].concat()))
        .tx(Tx::locktime(1000))
        .rejects();
}

#[test]
fn rejects_nine_byte_preimage() {
    // The message preimage must be exactly eight bytes.
    base(1000, 100000)
        .message(move |_| {
            let preimage = [1000u32.to_be_bytes(), 100000u32.to_be_bytes(), [0u8; 4]].concat();
            let mut nine = preimage[..8].to_vec();
            nine.push(0);
            sha256(&nine)
        })
        .tx(Tx::locktime(1000))
        .rejects();
}

#[test]
fn rejects_oracle_signature_from_other_key() {
    // Owner key B signs the oracle digest, not oracle A.
    base(1000, 100000)
        .witness("ORACLE_SIG", "@MSG2")
        .message(move |_| oracle_digest(1000, 100000))
        .tx(Tx::locktime(1000))
        .rejects();
}

#[test]
fn rejects_invalid_oracle_signature() {
    base(1000, 100000).witness("ORACLE_SIG", "@INVALID").tx(Tx::locktime(1000)).rejects();
}

#[test]
fn rejects_owner_signature_in_oracle_slot() {
    // A transaction signature does not verify as an oracle report signature.
    base(1000, 100000).witness("ORACLE_SIG", "@SIG1").tx(Tx::locktime(1000)).rejects();
}

#[test]
fn rejects_invalid_owner_signature() {
    valid(1000, 100000).witness("OWNER_SIG", "@INVALID").tx(Tx::locktime(1000)).rejects();
}

#[test]
fn rejects_owner_signature_from_oracle_key() {
    valid(1000, 100000).witness("OWNER_SIG", "@SIG1").tx(Tx::locktime(1000)).rejects();
}

#[test]
fn rejects_owner_signature_over_other_outputs() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Tx::locktime(1000)
    };
    valid(1000, 100000).signed_tx(Tx::locktime(1000)).tx(changed).rejects();
}

#[test]
fn rejects_owner_signature_over_other_locktime() {
    valid(1000, 100000).signed_tx(Tx::locktime(2000)).tx(Tx::locktime(3000)).rejects();
}

#[test]
fn rejects_owner_signature_over_other_inputs() {
    let more = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Tx::locktime(2000)
    };
    valid(1000, 100000).signed_tx(Tx::locktime(2000)).tx(more).rejects();
}
