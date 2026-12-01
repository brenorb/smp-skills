//! Offline execution tests for the oracle-gated holding vault.
//!
//! Oracle A and owner B are the x-only keys of secrets 1 and 2 (the fixture's
//! deterministic keys @PK1/@SIG1 and @PK2/@SIG2). Owner signatures use the
//! fixture's native sighash signing. Oracle signatures are produced here over
//! SHA256(BE32(height) || BE32(price)), since the fixture only signs sighash.
mod common;

use common::{evaluate, Failure, Tx};
use simplex::simplicityhl::elements::hashes::sha256;
use simplex::simplicityhl::simplicity::bitcoin::secp256k1;

const SOURCE: &str = include_str!("../simf/contract.simf");

const ORACLE_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const OWNER_B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const KEY_C: &str = "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9";

const PARAMS: [(&str, &str); 2] = [("ORACLE", ORACLE_A), ("OWNER", OWNER_B)];

fn keypair(secret_value: u8) -> secp256k1::Keypair {
    let secp = secp256k1::Secp256k1::new();
    let mut bytes = [0u8; 32];
    bytes[31] = secret_value;
    let secret = secp256k1::SecretKey::from_slice(&bytes).unwrap();
    secp256k1::Keypair::from_secret_key(&secp, &secret)
}

fn x_only_hex(secret_value: u8) -> String {
    format!("0x{}", keypair(secret_value).x_only_public_key().0)
}

/// Oracle digest: SHA256 over exactly 8 bytes, BE32(height) || BE32(price).
fn report_digest(height: u32, price: u32) -> [u8; 32] {
    let mut preimage = Vec::new();
    preimage.extend_from_slice(&height.to_be_bytes());
    preimage.extend_from_slice(&price.to_be_bytes());
    assert_eq!(preimage.len(), 8);
    sha256::Hash::hash(&preimage).to_byte_array()
}

fn schnorr_hex(secret_value: u8, digest: [u8; 32]) -> String {
    let secp = secp256k1::Secp256k1::new();
    let message = secp256k1::Message::from_digest(digest);
    format!("0x{}", secp.sign_schnorr_no_aux_rand(&message, &keypair(secret_value)))
}

fn oracle_sig(secret_value: u8, height: u32, price: u32) -> String {
    schnorr_hex(secret_value, report_digest(height, price))
}

fn run_with(
    parameters: &[(&str, &str)],
    height: u32,
    price: u32,
    oracle: &str,
    owner: &str,
    tx: Tx,
) -> Result<(), Failure> {
    let height = height.to_string();
    let price = price.to_string();
    evaluate(
        SOURCE,
        parameters,
        &[
            ("REPORT_HEIGHT", height.as_str()),
            ("REPORT_PRICE", price.as_str()),
            ("ORACLE_SIG", oracle),
            ("OWNER_SIG", owner),
        ],
        tx,
    )
}

/// Valid oracle signature from key 1 and owner signature from key 2 over the real sighash.
fn run(height: u32, price: u32, tx: Tx) -> Result<(), Failure> {
    run_with(&PARAMS, height, price, &oracle_sig(1, height, price), "@SIG2", tx)
}

fn tx_locked(locktime: u32) -> Tx {
    Tx {
        locktime,
        ..Tx::default()
    }
}

fn assert_accepts(result: Result<(), Failure>) {
    if let Err(failure) = result {
        panic!("expected acceptance, got {failure:?}");
    }
}

fn assert_rejects(result: Result<(), Failure>) {
    match result {
        Ok(()) => panic!("expected rejection, but the spend was accepted"),
        Err(failure) => assert_eq!(
            failure.stage, "execution",
            "rejection must come from policy execution: {failure:?}"
        ),
    }
}

#[test]
fn fixture_keys_match_parameters() {
    assert_eq!(x_only_hex(1), ORACLE_A);
    assert_eq!(x_only_hex(2), OWNER_B);
    assert_eq!(x_only_hex(3), KEY_C);
}

// ---- acceptance ----

#[test]
fn accepts_minimum_report_with_lock_equal_to_report_height() {
    assert_accepts(run(1000, 100000, tx_locked(1000)));
}

#[test]
fn accepts_higher_report_with_higher_transaction_lock() {
    assert_accepts(run(1500, 250000, tx_locked(1600)));
}

#[test]
fn accepts_transaction_lock_far_above_report_height() {
    assert_accepts(run(1000, 100000, tx_locked(4_000_000)));
}

// ---- report height gate ----

#[test]
fn rejects_report_height_below_1000() {
    assert_rejects(run(999, 100000, tx_locked(999)));
}

// ---- price gate ----

#[test]
fn rejects_price_below_100000() {
    assert_rejects(run(1000, 99999, tx_locked(1000)));
}

// ---- effective transaction lock height ----

#[test]
fn rejects_transaction_lock_below_report_height() {
    assert_rejects(run(1000, 100000, tx_locked(999)));
}

#[test]
fn rejects_zero_locktime_without_height_lock() {
    assert_rejects(run(1000, 100000, tx_locked(0)));
}

#[test]
fn rejects_time_based_locktime_as_zero_effective_height() {
    assert_rejects(run(1000, 100000, tx_locked(500_000_000)));
}

#[test]
fn rejects_height_lock_with_final_sequence() {
    let tx = Tx {
        locktime: 2000,
        sequence: 0xffffffff,
        ..Tx::default()
    };
    assert_rejects(run(1000, 100000, tx));
}

// ---- oracle signature ----

#[test]
fn rejects_oracle_signature_from_other_key() {
    assert_rejects(run_with(
        &PARAMS,
        1000,
        100000,
        &oracle_sig(2, 1000, 100000),
        "@SIG2",
        tx_locked(1000),
    ));
}

#[test]
fn rejects_oracle_parameter_mismatch() {
    let params = [("ORACLE", KEY_C), ("OWNER", OWNER_B)];
    assert_rejects(run_with(
        &params,
        1000,
        100000,
        &oracle_sig(1, 1000, 100000),
        "@SIG2",
        tx_locked(1000),
    ));
}

#[test]
fn rejects_oracle_signature_for_other_price() {
    assert_rejects(run_with(
        &PARAMS,
        1000,
        100001,
        &oracle_sig(1, 1000, 100000),
        "@SIG2",
        tx_locked(1000),
    ));
}

#[test]
fn rejects_oracle_signature_for_other_height() {
    assert_rejects(run_with(
        &PARAMS,
        1001,
        100000,
        &oracle_sig(1, 1000, 100000),
        "@SIG2",
        tx_locked(1001),
    ));
}

#[test]
fn rejects_oracle_signature_over_little_endian_preimage() {
    let mut preimage = Vec::new();
    preimage.extend_from_slice(&1000u32.to_le_bytes());
    preimage.extend_from_slice(&100000u32.to_le_bytes());
    let digest = sha256::Hash::hash(&preimage).to_byte_array();
    assert_rejects(run_with(
        &PARAMS,
        1000,
        100000,
        &schnorr_hex(1, digest),
        "@SIG2",
        tx_locked(1000),
    ));
}

#[test]
fn rejects_invalid_oracle_signature() {
    assert_rejects(run_with(&PARAMS, 1000, 100000, "@INVALID", "@SIG2", tx_locked(1000)));
}

#[test]
fn rejects_owner_signature_in_oracle_slot() {
    assert_rejects(run_with(&PARAMS, 1000, 100000, "@SIG2", "@SIG2", tx_locked(1000)));
}

// ---- owner signature ----

#[test]
fn rejects_invalid_owner_signature() {
    assert_rejects(run_with(
        &PARAMS,
        1000,
        100000,
        &oracle_sig(1, 1000, 100000),
        "@INVALID",
        tx_locked(1000),
    ));
}

#[test]
fn rejects_owner_signature_from_oracle_key() {
    assert_rejects(run_with(
        &PARAMS,
        1000,
        100000,
        &oracle_sig(1, 1000, 100000),
        "@SIG1",
        tx_locked(1000),
    ));
}

#[test]
fn rejects_owner_signature_over_altered_transaction() {
    let tx = Tx {
        locktime: 1000,
        mutate_output_after_signing: true,
        ..Tx::default()
    };
    assert_rejects(run(1000, 100000, tx));
}
