mod common;

use common::{evaluate, Failure, Tx};
use simplex::simplicityhl::elements::hashes::sha256;
use simplex::simplicityhl::simplicity::bitcoin::secp256k1;

const SOURCE: &str = include_str!("../simf/contract.simf");

// ORACLE = A (secret 1), OWNER = B (secret 2).
const ORACLE_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const OWNER_B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const ARGS: [(&str, &str); 2] = [("ORACLE", ORACLE_A), ("OWNER", OWNER_B)];

/// Owner's correct signature over the fixture transaction digest (fixture key 2 = B).
const OWNER_OK: &str = "@SIG2";

fn keypair(secret: u8) -> secp256k1::Keypair {
    let secp = secp256k1::Secp256k1::new();
    let mut bytes = [0u8; 32];
    bytes[31] = secret;
    let key = secp256k1::SecretKey::from_slice(&bytes).unwrap();
    secp256k1::Keypair::from_secret_key(&secp, &key)
}

fn xonly_hex(secret: u8) -> String {
    format!("0x{}", keypair(secret).x_only_public_key().0)
}

fn sign_digest(digest: [u8; 32], secret: u8) -> String {
    let secp = secp256k1::Secp256k1::new();
    let message = secp256k1::Message::from_digest(digest);
    format!("0x{}", secp.sign_schnorr_no_aux_rand(&message, &keypair(secret)))
}

/// Oracle message digest: H(BE32(height) || BE32(price)), exactly 8 preimage bytes.
fn oracle_digest(height: u32, price: u32) -> [u8; 32] {
    let mut preimage = Vec::with_capacity(8);
    preimage.extend_from_slice(&height.to_be_bytes());
    preimage.extend_from_slice(&price.to_be_bytes());
    sha256::Hash::hash(&preimage).to_byte_array()
}

fn oracle_sig(height: u32, price: u32, secret: u8) -> String {
    sign_digest(oracle_digest(height, price), secret)
}

fn run(tx: Tx, height: u32, price: u32, oracle: &str, owner: &str) -> Result<(), Failure> {
    let h = height.to_string();
    let p = price.to_string();
    evaluate(
        SOURCE,
        &ARGS,
        &[
            ("REPORT_HEIGHT", h.as_str()),
            ("REPORT_PRICE", p.as_str()),
            ("ORACLE_SIG", oracle),
            ("OWNER_SIG", owner),
        ],
        tx,
    )
}

fn accepted(tx: Tx, height: u32, price: u32) -> Result<(), Failure> {
    run(tx, height, price, &oracle_sig(height, price, 1), OWNER_OK)
}

fn assert_accepted(result: Result<(), Failure>) {
    if let Err(e) = result {
        panic!("expected acceptance, got {e:?}");
    }
}

fn assert_rejected(result: Result<(), Failure>) {
    match result {
        Ok(()) => panic!("expected rejection, but the program accepted"),
        Err(e) => assert_eq!(e.stage, "execution", "not a policy rejection: {e:?}"),
    }
}

fn tx_with_locktime(locktime: u32) -> Tx {
    Tx { locktime, ..Tx::default() }
}

#[test]
fn fixture_keys_match_literals() {
    assert_eq!(xonly_hex(1), ORACLE_A);
    assert_eq!(xonly_hex(2), OWNER_B);
}

// ---- acceptance ----

#[test]
fn accepts_minimum_height_and_price_with_equal_lock() {
    assert_accepted(accepted(tx_with_locktime(1000), 1000, 100000));
}

#[test]
fn accepts_tx_lock_above_report_height() {
    assert_accepted(accepted(tx_with_locktime(5000), 1000, 100000));
}

#[test]
fn accepts_large_report_values() {
    assert_accepted(accepted(tx_with_locktime(2500), 2000, u32::MAX));
}

// ---- report height / price gates (oracle and owner signatures valid) ----

#[test]
fn rejects_report_height_below_1000() {
    assert_rejected(accepted(tx_with_locktime(1000), 999, 100000));
}

#[test]
fn rejects_report_price_below_100000() {
    assert_rejected(accepted(tx_with_locktime(1000), 1000, 99999));
}

#[test]
fn rejects_zero_height_and_price() {
    assert_rejected(accepted(tx_with_locktime(1000), 0, 0));
}

// ---- effective transaction lock height ----

#[test]
fn rejects_tx_lock_below_report_height() {
    assert_rejected(accepted(tx_with_locktime(999), 1000, 100000));
}

#[test]
fn rejects_zero_tx_lock() {
    assert_rejected(accepted(tx_with_locktime(0), 1000, 100000));
}

#[test]
fn rejects_final_sequence_even_with_high_locktime() {
    let tx = Tx { locktime: 5000, sequence: 0xffff_ffff, ..Tx::default() };
    assert_rejected(accepted(tx, 1000, 100000));
}

#[test]
fn rejects_time_based_locktime() {
    // Raw locktime >= 500000000 is a time lock, so effective height is zero.
    assert_rejected(accepted(tx_with_locktime(500_000_000), 1000, 100000));
    assert_rejected(accepted(tx_with_locktime(1_000_000_000), 1000, 100000));
}

// ---- oracle signature ----

#[test]
fn rejects_oracle_signature_for_different_price() {
    let sig = oracle_sig(1000, 100001, 1);
    assert_rejected(run(tx_with_locktime(1000), 1000, 100000, &sig, OWNER_OK));
}

#[test]
fn rejects_oracle_signature_for_different_height() {
    let sig = oracle_sig(1001, 100000, 1);
    assert_rejected(run(tx_with_locktime(1000), 1000, 100000, &sig, OWNER_OK));
}

#[test]
fn rejects_oracle_signature_from_non_oracle_key() {
    let sig = oracle_sig(1000, 100000, 2);
    assert_rejected(run(tx_with_locktime(1000), 1000, 100000, &sig, OWNER_OK));
}

#[test]
fn rejects_oracle_signature_over_nine_byte_preimage() {
    let mut preimage = Vec::new();
    preimage.extend_from_slice(&1000u32.to_be_bytes());
    preimage.extend_from_slice(&100000u32.to_be_bytes());
    preimage.push(0);
    let digest = sha256::Hash::hash(&preimage).to_byte_array();
    let sig = sign_digest(digest, 1);
    assert_rejected(run(tx_with_locktime(1000), 1000, 100000, &sig, OWNER_OK));
}

#[test]
fn rejects_oracle_signature_over_unhashed_preimage() {
    // The oracle must sign H(preimage); signing the raw 8 bytes (zero-padded to a
    // 32-byte digest) must be rejected.
    let mut padded = [0u8; 32];
    padded[..4].copy_from_slice(&1000u32.to_be_bytes());
    padded[4..8].copy_from_slice(&100000u32.to_be_bytes());
    let sig = sign_digest(padded, 1);
    assert_rejected(run(tx_with_locktime(1000), 1000, 100000, &sig, OWNER_OK));
}

#[test]
fn accepts_oracle_signature_over_hashed_preimage() {
    // Positive control for the test above: the same key signing H(preimage) is accepted.
    let sig = sign_digest(oracle_digest(1000, 100000), 1);
    assert_accepted(run(tx_with_locktime(1000), 1000, 100000, &sig, OWNER_OK));
}

#[test]
fn rejects_invalid_oracle_signature() {
    assert_rejected(run(tx_with_locktime(1000), 1000, 100000, "@INVALID", OWNER_OK));
}

// ---- owner signature ----

#[test]
fn rejects_invalid_owner_signature() {
    let sig = oracle_sig(1000, 100000, 1);
    assert_rejected(run(tx_with_locktime(1000), 1000, 100000, &sig, "@INVALID"));
}

#[test]
fn rejects_owner_signature_from_oracle_key() {
    let sig = oracle_sig(1000, 100000, 1);
    assert_rejected(run(tx_with_locktime(1000), 1000, 100000, &sig, "@SIG1"));
}

#[test]
fn rejects_owner_signature_from_third_key() {
    let sig = oracle_sig(1000, 100000, 1);
    assert_rejected(run(tx_with_locktime(1000), 1000, 100000, &sig, "@SIG3"));
}

#[test]
fn rejects_owner_signature_after_output_mutation() {
    let tx = Tx { mutate_output_after_signing: true, ..tx_with_locktime(1000) };
    assert_rejected(accepted(tx, 1000, 100000));
}
