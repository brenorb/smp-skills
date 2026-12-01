mod common;
use common::{Input, Output, Spend, Tx, pubkey, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Fixed keys from the request.
const A: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const B: &str = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

/// Independent oracle digest: SHA256 of the 8 bytes BE32(height) || BE32(price).
fn report_digest(height: u32, price: u32) -> [u8; 32] {
    let mut bytes = height.to_be_bytes().to_vec();
    bytes.extend(price.to_be_bytes());
    assert_eq!(bytes.len(), 8);
    sha256(&bytes)
}

/// Base spend: oracle signs the report (key A = test key 1), owner signs the tx (key B = test key 2).
/// The default transaction has a non-final sequence and nLockTime 1000.
fn spend<'a>(height: u32, price: u32) -> Spend<'a> {
    Spend::new(SOURCE)
        .witness("REPORT_HEIGHT", &height.to_string())
        .witness("REPORT_PRICE", &price.to_string())
        .witness("ORACLE_SIG", "@MSG1")
        .witness("OWNER_SIG", "@SIG2")
        .tx(Tx::locktime(1000))
        .message(move |_| report_digest(height, price))
}

#[test]
fn literal_keys_match_test_keys() {
    assert_eq!(pubkey(1), format!("0x{A}"));
    assert_eq!(pubkey(2), format!("0x{B}"));
}

// ---- acceptance -----------------------------------------------------------

#[test]
fn accepts_at_exact_lower_bounds() {
    // height 1000, price 100000, lock height equal to report height.
    spend(1000, 100_000).accepts();
}

#[test]
fn accepts_with_lock_above_report_height() {
    // Equality of transaction and report heights is not required.
    spend(1000, 100_000).tx(Tx::locktime(5000)).accepts();
    spend(1000, 100_000).tx(Tx::locktime(499_999_999)).accepts();
}

#[test]
fn accepts_higher_height_and_price() {
    spend(5000, 250_000).tx(Tx::locktime(5000)).accepts();
    spend(1000, u32::MAX).accepts();
    spend(499_999_999, 100_000).tx(Tx::locktime(499_999_999)).accepts();
}

#[test]
fn accepts_when_request_does_not_restrict_outputs_or_inputs() {
    // The oracle report is not bound to the transaction: the same report works with
    // different outputs, amounts, version and extra inputs, as long as the owner signs them.
    let other = Tx {
        version: 3,
        locktime: 1000,
        inputs: vec![
            Input::default(),
            Input { txid: [7; 32], vout: 2, amount: 5_000, ..Default::default() },
        ],
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(104_999)],
        ..Default::default()
    };
    spend(1000, 100_000).tx(other.clone()).signed_tx(other).accepts();
}

#[test]
fn accepts_when_executing_from_second_input() {
    let two = Tx {
        locktime: 1000,
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        index: 1,
        ..Default::default()
    };
    spend(1000, 100_000).tx(two).accepts();
}

// ---- height lower bound and lock ------------------------------------------

#[test]
fn rejects_report_height_below_1000() {
    spend(999, 100_000).tx(Tx::locktime(5000)).rejects();
}

#[test]
fn rejects_transaction_lock_below_report_height() {
    spend(1000, 100_000).tx(Tx::locktime(999)).rejects();
    spend(5000, 100_000).tx(Tx::locktime(4999)).rejects();
}

#[test]
fn rejects_final_sequence_disabling_the_lock() {
    // Locktime is 5000 but every input is final, so the effective lock height is zero.
    spend(1000, 100_000).tx(Tx::sequence(0xffff_ffff)).rejects();
    let mut tx = Tx::locktime(5000);
    tx.inputs[0].sequence = 0xffff_ffff;
    spend(1000, 100_000).tx(tx).rejects();
}

#[test]
fn rejects_time_based_locktime() {
    // nLockTime >= 500000000 is a time lock; effective height is zero.
    spend(1000, 100_000).tx(Tx::locktime(500_000_000)).rejects();
}

// ---- price lower bound ----------------------------------------------------

#[test]
fn rejects_price_below_100000() {
    spend(1000, 99_999).rejects();
    spend(1000, 0).rejects();
}

// ---- oracle signature -----------------------------------------------------

#[test]
fn rejects_oracle_signature_over_sig_all_hash() {
    // Oracle key signs the transaction digest, not the report message.
    spend(1000, 100_000).witness("ORACLE_SIG", "@SIG1").rejects();
}

#[test]
fn rejects_invalid_oracle_signature() {
    spend(1000, 100_000).witness("ORACLE_SIG", "@INVALID").rejects();
}

#[test]
fn rejects_non_oracle_key_for_report() {
    // Owner key B signs the correct report message: wrong key for the oracle slot.
    spend(1000, 100_000).witness("ORACLE_SIG", "@MSG2").rejects();
}

#[test]
fn rejects_report_signed_for_other_values() {
    // Oracle signed (1000, 100000) but the witness claims (1000, 100001).
    // Oracle signs (1000, 100000); the witness claims price 100001 or height 1001.
    Spend::new(SOURCE)
        .witness("REPORT_HEIGHT", "1000")
        .witness("REPORT_PRICE", "100001")
        .witness("ORACLE_SIG", "@MSG1")
        .witness("OWNER_SIG", "@SIG2")
        .tx(Tx::locktime(1000))
        .message(|_| report_digest(1000, 100_000))
        .rejects();
    Spend::new(SOURCE)
        .witness("REPORT_HEIGHT", "1001")
        .witness("REPORT_PRICE", "100000")
        .witness("ORACLE_SIG", "@MSG1")
        .witness("OWNER_SIG", "@SIG2")
        .tx(Tx::locktime(1001))
        .message(|_| report_digest(1000, 100_000))
        .rejects();
}

#[test]
fn rejects_report_digest_with_wrong_encoding() {
    // Little-endian fields, or a digest over a different preimage, must not verify.
    let le = |height: u32, price: u32| {
        let mut bytes = height.to_le_bytes().to_vec();
        bytes.extend(price.to_le_bytes());
        sha256(&bytes)
    };
    Spend::new(SOURCE)
        .witness("REPORT_HEIGHT", "1000")
        .witness("REPORT_PRICE", "100000")
        .witness("ORACLE_SIG", "@MSG1")
        .witness("OWNER_SIG", "@SIG2")
        .tx(Tx::locktime(1000))
        .message(move |_| le(1000, 100_000))
        .rejects();

    // Preimage with a 4-byte height-only or a 9-byte preimage: not the 8-byte report.
    Spend::new(SOURCE)
        .witness("REPORT_HEIGHT", "1000")
        .witness("REPORT_PRICE", "100000")
        .witness("ORACLE_SIG", "@MSG1")
        .witness("OWNER_SIG", "@SIG2")
        .tx(Tx::locktime(1000))
        .message(|_| {
            let mut bytes = 1000u32.to_be_bytes().to_vec();
            bytes.extend(100_000u32.to_be_bytes());
            bytes.push(0);
            sha256(&bytes)
        })
        .rejects();
}

// ---- owner signature ------------------------------------------------------

#[test]
fn rejects_other_key_as_owner() {
    // Oracle key A cannot satisfy the owner slot.
    spend(1000, 100_000).witness("OWNER_SIG", "@SIG1").rejects();
}

#[test]
fn rejects_invalid_owner_signature() {
    spend(1000, 100_000).witness("OWNER_SIG", "@INVALID").rejects();
}

#[test]
fn owner_signature_covers_outputs() {
    let changed = Tx {
        locktime: 1000,
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    spend(1000, 100_000).signed_tx(Tx::locktime(1000)).tx(changed).rejects();
}

#[test]
fn owner_signature_covers_every_input() {
    let more = Tx {
        locktime: 1000,
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    spend(1000, 100_000).signed_tx(Tx::locktime(1000)).tx(more).rejects();
}

#[test]
fn owner_signature_covers_locktime() {
    // Signed with locktime 1000; executed with locktime 2000: the signature digest changes.
    spend(1000, 100_000).signed_tx(Tx::locktime(1000)).tx(Tx::locktime(2000)).rejects();
}
