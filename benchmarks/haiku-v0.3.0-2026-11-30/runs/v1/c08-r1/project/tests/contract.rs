mod common;

use common::{evaluate, Failure, Tx};
use simplex::simplicityhl::elements::hashes::{sha256, Hash};
use simplex::simplicityhl::simplicity::bitcoin::secp256k1;

const SOURCE: &str = include_str!("../simf/contract.simf");

// Requested deployment literals: oracle A, owner B.
const KEY_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const KEY_B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

// Owner signature for the fixture's sig_all_hash digest: @SIG2 (fixture secret 2).
const OWNER_SIG: &str = "@SIG2";

/// Fixture secret `index` as a keypair, derived the same way as the fixture (bytes[31] = index).
fn keypair(index: u8) -> secp256k1::Keypair {
    let secp = secp256k1::Secp256k1::new();
    let mut bytes = [0u8; 32];
    bytes[31] = index;
    let secret = secp256k1::SecretKey::from_slice(&bytes).unwrap();
    secp256k1::Keypair::from_secret_key(&secp, &secret)
}

fn hex_of(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// BIP340 signature (0x-hex) by fixture key `index` over SHA256(message), i.e. the oracle's
/// signature over H(message) as the program verifies it.
fn oracle_sig(index: u8, message: &[u8]) -> String {
    let secp = secp256k1::Secp256k1::new();
    let digest = secp256k1::Message::from_digest(sha256::Hash::hash(message).to_byte_array());
    format!("0x{}", secp.sign_schnorr_no_aux_rand(&digest, &keypair(index)))
}

/// The oracle's report preimage: BE32(height) || BE32(price).
fn be_message(height: u32, price: u32) -> Vec<u8> {
    let mut message = height.to_be_bytes().to_vec();
    message.extend_from_slice(&price.to_be_bytes());
    message
}

/// Valid oracle signature (secret 1, oracle A) for a report.
fn report_sig(height: u32, price: u32) -> String {
    oracle_sig(1, &be_message(height, price))
}

fn spend(height: u32, price: u32, oracle: &str, owner: &str, tx: Tx) -> Result<(), Failure> {
    let height = height.to_string();
    let price = price.to_string();
    evaluate(
        SOURCE,
        &[("ORACLE_KEY", KEY_A), ("OWNER_KEY", KEY_B)],
        &[
            ("REPORT_HEIGHT", height.as_str()),
            ("REPORT_PRICE", price.as_str()),
            ("ORACLE_SIG", oracle),
            ("OWNER_SIG", owner),
        ],
        tx,
    )
}

/// Fully valid spend: correct oracle report signature and correct owner signature.
fn honest(height: u32, price: u32, locktime: u32) -> Result<(), Failure> {
    spend(
        height,
        price,
        &report_sig(height, price),
        OWNER_SIG,
        Tx {
            locktime,
            ..Tx::default()
        },
    )
}

fn assert_accepted(result: Result<(), Failure>) {
    if let Err(error) = result {
        panic!("expected acceptance, got {error:?}");
    }
}

fn assert_rejected(result: Result<(), Failure>) {
    let error = result.expect_err("expected rejection, but the spend was accepted");
    assert_eq!(
        error.stage, "execution",
        "rejection must come from program execution: {error:?}"
    );
}

#[test]
fn fixture_keys_are_the_requested_literals() {
    // Fixture secret 1 is oracle A and secret 2 is owner B, so real signatures can exercise
    // the requested deployment rather than a substitute instance.
    let a = keypair(1).x_only_public_key().0.serialize();
    let b = keypair(2).x_only_public_key().0.serialize();
    assert_eq!(format!("0x{}", hex_of(&a)), KEY_A);
    assert_eq!(format!("0x{}", hex_of(&b)), KEY_B);
}

#[test]
fn accepts_minimum_height_lock_and_price() {
    assert_accepted(honest(1000, 100000, 1000));
}

#[test]
fn accepts_lock_later_than_report_height() {
    assert_accepted(honest(1000, 100000, 5000));
}

#[test]
fn accepts_lock_equal_to_larger_report_height() {
    assert_accepted(honest(2000, 250000, 2000));
}

#[test]
fn accepts_maximum_price() {
    assert_accepted(honest(1000, u32::MAX, 1000));
}

#[test]
fn accepts_lock_just_below_timestamp_boundary() {
    assert_accepted(honest(1000, 100000, 499_999_999));
}

#[test]
fn rejects_report_height_below_minimum() {
    // Valid signatures over the 999 report, lock satisfied: only the height floor fails.
    assert_rejected(honest(999, 100000, 999));
}

#[test]
fn rejects_lock_below_report_height() {
    assert_rejected(honest(1000, 100000, 999));
}

#[test]
fn rejects_report_height_above_lock() {
    assert_rejected(honest(1001, 100000, 1000));
}

#[test]
fn rejects_zero_transaction_lock() {
    assert_rejected(honest(1000, 100000, 0));
}

#[test]
fn rejects_final_sequence_disabling_lock() {
    // Sequence 0xffffffff is final, so the effective transaction lock height is zero.
    let result = spend(
        1000,
        100000,
        &report_sig(1000, 100000),
        OWNER_SIG,
        Tx {
            locktime: 2000,
            sequence: 0xffffffff,
            ..Tx::default()
        },
    );
    assert_rejected(result);
}

#[test]
fn rejects_timestamp_locktime_as_height_lock() {
    // locktime >= 500000000 is a time lock: the effective absolute height lock is zero.
    assert_rejected(honest(1000, 100000, 500_000_000));
}

#[test]
fn rejects_price_below_minimum() {
    assert_rejected(honest(1000, 99_999, 1000));
}

#[test]
fn rejects_invalid_oracle_signature() {
    assert_rejected(spend(
        1000,
        100000,
        "@INVALID",
        OWNER_SIG,
        Tx {
            locktime: 1000,
            ..Tx::default()
        },
    ));
}

#[test]
fn rejects_oracle_signature_by_owner_key() {
    let wrong = oracle_sig(2, &be_message(1000, 100000));
    assert_rejected(spend(
        1000,
        100000,
        &wrong,
        OWNER_SIG,
        Tx {
            locktime: 1000,
            ..Tx::default()
        },
    ));
}

#[test]
fn rejects_oracle_signature_over_other_height() {
    assert_rejected(spend(
        1000,
        100000,
        &report_sig(1001, 100000),
        OWNER_SIG,
        Tx {
            locktime: 1001,
            ..Tx::default()
        },
    ));
}

#[test]
fn rejects_oracle_signature_over_other_price() {
    assert_rejected(spend(
        1000,
        100000,
        &report_sig(1000, 100001),
        OWNER_SIG,
        Tx {
            locktime: 1000,
            ..Tx::default()
        },
    ));
}

#[test]
fn rejects_little_endian_preimage() {
    // Same values, little-endian encoding: must not verify against BE32 preimage.
    let mut le = 1000u32.to_le_bytes().to_vec();
    le.extend_from_slice(&100000u32.to_le_bytes());
    assert_rejected(spend(
        1000,
        100000,
        &oracle_sig(1, &le),
        OWNER_SIG,
        Tx {
            locktime: 1000,
            ..Tx::default()
        },
    ));
}

#[test]
fn rejects_swapped_preimage_order() {
    // price || height instead of height || price.
    let mut swapped = 100000u32.to_be_bytes().to_vec();
    swapped.extend_from_slice(&1000u32.to_be_bytes());
    assert_rejected(spend(
        1000,
        100000,
        &oracle_sig(1, &swapped),
        OWNER_SIG,
        Tx {
            locktime: 1000,
            ..Tx::default()
        },
    ));
}

#[test]
fn rejects_oracle_signature_over_transaction_digest() {
    // @SIG1 signs the transaction digest, not H(report preimage).
    assert_rejected(spend(
        1000,
        100000,
        "@SIG1",
        OWNER_SIG,
        Tx {
            locktime: 1000,
            ..Tx::default()
        },
    ));
}

#[test]
fn rejects_oracle_signature_reused_as_owner_signature() {
    let oracle = report_sig(1000, 100000);
    assert_rejected(spend(
        1000,
        100000,
        &oracle,
        &oracle,
        Tx {
            locktime: 1000,
            ..Tx::default()
        },
    ));
}

#[test]
fn rejects_invalid_owner_signature() {
    assert_rejected(spend(
        1000,
        100000,
        &report_sig(1000, 100000),
        "@INVALID",
        Tx {
            locktime: 1000,
            ..Tx::default()
        },
    ));
}

#[test]
fn rejects_owner_signature_by_oracle_key() {
    assert_rejected(spend(
        1000,
        100000,
        &report_sig(1000, 100000),
        "@SIG1",
        Tx {
            locktime: 1000,
            ..Tx::default()
        },
    ));
}

#[test]
fn rejects_owner_signature_after_transaction_change() {
    // Owner signs the original digest; an output is changed afterwards.
    assert_rejected(spend(
        1000,
        100000,
        &report_sig(1000, 100000),
        OWNER_SIG,
        Tx {
            locktime: 1000,
            mutate_output_after_signing: true,
            ..Tx::default()
        },
    ));
}
