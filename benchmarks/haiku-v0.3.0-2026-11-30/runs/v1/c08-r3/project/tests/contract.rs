mod common;

use common::{evaluate, Failure, Tx};
use simplex::simplicityhl::elements::hashes::{sha256, Hash as _};
use simplex::simplicityhl::simplicity::bitcoin::secp256k1;

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Oracle A: x-only key of secret 1 (generator G).
const ORACLE: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
/// Owner B: x-only key of secret 2 (2G).
const OWNER: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

/// Fixture witness placeholders: @SIG2 is the owner (secret 2) signature over the tx digest.
const OWNER_SIG_OK: &str = "@SIG2";
/// Signed by oracle A's key (secret 1) instead of the owner: must not satisfy the owner gate.
const OWNER_SIG_FROM_ORACLE: &str = "@SIG1";
const ZERO_SIG: &str = "@INVALID";

fn keypair(secret_byte: u8) -> secp256k1::Keypair {
    let secp = secp256k1::Secp256k1::new();
    let mut bytes = [0u8; 32];
    bytes[31] = secret_byte;
    let secret = secp256k1::SecretKey::from_slice(&bytes).unwrap();
    secp256k1::Keypair::from_secret_key(&secp, &secret)
}

/// Schnorr signature (hex literal) over SHA256(preimage) by the given secret key.
fn sign_preimage(secret_byte: u8, preimage: &[u8]) -> String {
    let secp = secp256k1::Secp256k1::new();
    let digest = sha256::Hash::hash(preimage).to_byte_array();
    let msg = secp256k1::Message::from_digest(digest);
    format!("0x{}", secp.sign_schnorr_no_aux_rand(&msg, &keypair(secret_byte)))
}

/// Oracle signature over H(BE32(height) || BE32(price)) by secret `secret_byte`.
fn oracle_sig_by(secret_byte: u8, height: u32, price: u32) -> String {
    let mut preimage = Vec::with_capacity(8);
    preimage.extend_from_slice(&height.to_be_bytes());
    preimage.extend_from_slice(&price.to_be_bytes());
    sign_preimage(secret_byte, &preimage)
}

/// Correct oracle A signature for the given report.
fn oracle_sig(height: u32, price: u32) -> String {
    oracle_sig_by(1, height, price)
}

fn run(height: u32, price: u32, oracle: &str, owner: &str, tx: Tx) -> Result<(), Failure> {
    let h = height.to_string();
    let p = price.to_string();
    evaluate(
        SOURCE,
        &[("ORACLE_KEY", ORACLE), ("OWNER_KEY", OWNER)],
        &[
            ("REPORT_HEIGHT", h.as_str()),
            ("REPORT_PRICE", p.as_str()),
            ("ORACLE_SIG", oracle),
            ("OWNER_SIG", owner),
        ],
        tx,
    )
}

fn tx_with_lock(locktime: u32) -> Tx {
    Tx {
        locktime,
        ..Tx::default()
    }
}

fn assert_accept(result: Result<(), Failure>, label: &str) {
    if let Err(f) = result {
        panic!("{label}: expected acceptance, got {f:?}");
    }
}

fn assert_reject_execution(result: Result<(), Failure>, label: &str) {
    match result {
        Ok(()) => panic!("{label}: expected rejection, but the spend was accepted"),
        Err(f) => assert_eq!(f.stage, "execution", "{label}: unexpected failure {f:?}"),
    }
}

#[test]
fn fixture_keys_match_literal_keys() {
    let oracle = format!("0x{}", hex::encode(keypair(1).x_only_public_key().0.serialize()));
    let owner = format!("0x{}", hex::encode(keypair(2).x_only_public_key().0.serialize()));
    assert_eq!(oracle, ORACLE, "secret 1 must be oracle A");
    assert_eq!(owner, OWNER, "secret 2 must be owner B");
}

#[test]
fn accepts_valid_report_and_owner_signature() {
    // Minimum height, equal effective lock height, minimum price.
    assert_accept(
        run(1000, 100000, &oracle_sig(1000, 100000), OWNER_SIG_OK, tx_with_lock(1000)),
        "minimum boundary",
    );
}

#[test]
fn accepts_lock_above_report_height_and_higher_price() {
    // Equality of tx lock and report height is not required; lock may exceed it.
    assert_accept(
        run(5000, 250000, &oracle_sig(5000, 250000), OWNER_SIG_OK, tx_with_lock(600000)),
        "lock above report",
    );
}

#[test]
fn rejects_report_height_below_1000() {
    assert_reject_execution(
        run(999, 100000, &oracle_sig(999, 100000), OWNER_SIG_OK, tx_with_lock(999)),
        "height 999",
    );
}

#[test]
fn rejects_tx_lock_below_report_height() {
    assert_reject_execution(
        run(1000, 100000, &oracle_sig(1000, 100000), OWNER_SIG_OK, tx_with_lock(999)),
        "lock 999 < report 1000",
    );
}

#[test]
fn rejects_final_sequence_even_with_high_locktime() {
    // All inputs final => effective absolute lock height is zero.
    let tx = Tx {
        locktime: 5000,
        sequence: 0xffff_ffff,
        ..Tx::default()
    };
    assert_reject_execution(
        run(1000, 100000, &oracle_sig(1000, 100000), OWNER_SIG_OK, tx),
        "final sequence",
    );
}

#[test]
fn rejects_timestamp_locktime() {
    // Raw locktime >= 500000000 is a time lock; effective height is zero.
    assert_reject_execution(
        run(1000, 100000, &oracle_sig(1000, 100000), OWNER_SIG_OK, tx_with_lock(500_000_000)),
        "time-based locktime",
    );
}

#[test]
fn rejects_price_below_threshold() {
    assert_reject_execution(
        run(1000, 99999, &oracle_sig(1000, 99999), OWNER_SIG_OK, tx_with_lock(1000)),
        "price 99999",
    );
}

#[test]
fn rejects_oracle_signature_for_different_price() {
    assert_reject_execution(
        run(1000, 100000, &oracle_sig(1000, 100001), OWNER_SIG_OK, tx_with_lock(1000)),
        "oracle signed other price",
    );
}

#[test]
fn rejects_oracle_signature_for_different_height() {
    assert_reject_execution(
        run(1000, 100000, &oracle_sig(1001, 100000), OWNER_SIG_OK, tx_with_lock(1000)),
        "oracle signed other height",
    );
}

#[test]
fn rejects_oracle_signature_with_swapped_or_little_endian_encoding() {
    let mut swapped = Vec::new();
    swapped.extend_from_slice(&100000u32.to_be_bytes());
    swapped.extend_from_slice(&1000u32.to_be_bytes());
    let mut little = Vec::new();
    little.extend_from_slice(&1000u32.to_le_bytes());
    little.extend_from_slice(&100000u32.to_le_bytes());
    for (label, preimage) in [("swapped", swapped), ("little-endian", little)] {
        let sig = sign_preimage(1, &preimage);
        assert_reject_execution(
            run(1000, 100000, &sig, OWNER_SIG_OK, tx_with_lock(1000)),
            label,
        );
    }
}

#[test]
fn rejects_oracle_preimage_not_exactly_eight_bytes() {
    // Same report with a 9-byte preimage (extra trailing zero) must not verify.
    let mut nine = Vec::new();
    nine.extend_from_slice(&1000u32.to_be_bytes());
    nine.extend_from_slice(&100000u32.to_be_bytes());
    nine.push(0);
    let sig = sign_preimage(1, &nine);
    assert_reject_execution(
        run(1000, 100000, &sig, OWNER_SIG_OK, tx_with_lock(1000)),
        "9-byte preimage",
    );
}

#[test]
fn rejects_oracle_signature_from_non_oracle_key() {
    // Owner key (secret 2) signing the correct report is not the oracle.
    assert_reject_execution(
        run(1000, 100000, &oracle_sig_by(2, 1000, 100000), OWNER_SIG_OK, tx_with_lock(1000)),
        "non-oracle report signer",
    );
}

#[test]
fn rejects_invalid_oracle_signature() {
    assert_reject_execution(
        run(1000, 100000, ZERO_SIG, OWNER_SIG_OK, tx_with_lock(1000)),
        "zero oracle signature",
    );
}

#[test]
fn rejects_owner_signature_from_other_key() {
    assert_reject_execution(
        run(1000, 100000, &oracle_sig(1000, 100000), OWNER_SIG_FROM_ORACLE, tx_with_lock(1000)),
        "owner gate with oracle key signature",
    );
}

#[test]
fn rejects_invalid_owner_signature() {
    assert_reject_execution(
        run(1000, 100000, &oracle_sig(1000, 100000), ZERO_SIG, tx_with_lock(1000)),
        "zero owner signature",
    );
}

#[test]
fn rejects_owner_signature_after_transaction_mutation() {
    let tx = Tx {
        locktime: 1000,
        mutate_output_after_signing: true,
        ..Tx::default()
    };
    assert_reject_execution(
        run(1000, 100000, &oracle_sig(1000, 100000), OWNER_SIG_OK, tx),
        "output changed after owner signed",
    );
}

#[test]
fn rejects_missing_owner_witness() {
    let h = "1000".to_string();
    let p = "100000".to_string();
    let sig = oracle_sig(1000, 100000);
    let err = evaluate(
        SOURCE,
        &[("ORACLE_KEY", ORACLE), ("OWNER_KEY", OWNER)],
        &[("REPORT_HEIGHT", h.as_str()), ("REPORT_PRICE", p.as_str()), ("ORACLE_SIG", sig.as_str())],
        tx_with_lock(1000),
    )
    .unwrap_err();
    assert_eq!(err.stage, "satisfaction", "{err:?}");
}
