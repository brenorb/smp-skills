mod common;
use common::{evaluate, Tx};
use simplex::simplicityhl::elements::hashes::Hash;
use simplex::simplicityhl::simplicity::bitcoin::secp256k1;

const SOURCE: &str = include_str!("../simf/contract.simf");

fn oracle_signature(height: u32, price: u64) -> String {
    let mut report = [0u8; 12];
    report[..4].copy_from_slice(&height.to_be_bytes());
    report[4..].copy_from_slice(&price.to_be_bytes());
    let digest = simplex::simplicityhl::elements::hashes::sha256::Hash::hash(&report);
    let message = secp256k1::Message::from_digest(digest.to_byte_array());

    // Deterministic test-only key 1 is the oracle; key 2 is the owner.
    let mut secret_bytes = [0u8; 32];
    secret_bytes[31] = 1;
    let secret = secp256k1::SecretKey::from_slice(&secret_bytes).unwrap();
    let key = secp256k1::Keypair::from_secret_key(&secp256k1::Secp256k1::new(), &secret);
    let signature = secp256k1::Secp256k1::new().sign_schnorr_no_aux_rand(&message, &key);
    format!("0x{signature}")
}

fn spend(
    height: u32,
    price: u64,
    locktime: u32,
    oracle_sig: &str,
    owner_sig: &str,
    mutate_output_after_signing: bool,
) -> Result<(), common::Failure> {
    evaluate(
        SOURCE,
        &[("ORACLE_KEY", "@PK1"), ("OWNER_KEY", "@PK2")],
        &[
            ("ORACLE_HEIGHT", &height.to_string()),
            ("ORACLE_PRICE", &price.to_string()),
            ("ORACLE_SIGNATURE", oracle_sig),
            ("OWNER_SIGNATURE", owner_sig),
        ],
        Tx {
            locktime,
            mutate_output_after_signing,
            ..Tx::default()
        },
    )
}

fn assert_execution_rejection(result: Result<(), common::Failure>) {
    let error = result.expect_err("policy violation unexpectedly executed");
    assert_eq!(error.stage, "execution", "unexpected fixture failure: {error:?}");
}

#[test]
fn accepts_report_at_both_thresholds_with_matching_locktime() {
    let signature = oracle_signature(1000, 100000);
    assert!(spend(1000, 100000, 1000, &signature, "@SIG2", false).is_ok());
}

#[test]
fn accepts_values_above_threshold_when_locktime_matches_report_height() {
    let signature = oracle_signature(1001, 100001);
    assert!(spend(1001, 100001, 1001, &signature, "@SIG2", false).is_ok());
}

#[test]
fn rejects_report_height_below_minimum() {
    let signature = oracle_signature(999, 100000);
    assert_execution_rejection(spend(999, 100000, 999, &signature, "@SIG2", false));
}

#[test]
fn rejects_transaction_locktime_that_differs_from_report_height() {
    let signature = oracle_signature(1000, 100000);
    assert_execution_rejection(spend(1000, 100000, 1001, &signature, "@SIG2", false));
}

#[test]
fn rejects_price_below_target() {
    let signature = oracle_signature(1000, 99999);
    assert_execution_rejection(spend(1000, 99999, 1000, &signature, "@SIG2", false));
}

#[test]
fn rejects_oracle_signature_for_a_different_ordered_report() {
    let wrong_report_signature = oracle_signature(1000, 100001);
    assert_execution_rejection(spend(1000, 100000, 1000, &wrong_report_signature, "@SIG2", false));
}

#[test]
fn rejects_signature_over_the_swapped_report_pair() {
    let swapped_report_signature = oracle_signature(100000, 1000);
    assert_execution_rejection(spend(1000, 100000, 1000, &swapped_report_signature, "@SIG2", false));
}

#[test]
fn rejects_invalid_owner_signature() {
    let signature = oracle_signature(1000, 100000);
    assert_execution_rejection(spend(1000, 100000, 1000, &signature, "@INVALID", false));
}

#[test]
fn rejects_transaction_mutation_after_owner_signed_it() {
    let signature = oracle_signature(1000, 100000);
    assert_execution_rejection(spend(1000, 100000, 1000, &signature, "@SIG2", true));
}
