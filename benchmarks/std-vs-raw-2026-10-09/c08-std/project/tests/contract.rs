mod common;

use common::{evaluate, sign_digest, Tx};
use simplex::simplicityhl::elements::hashes::{sha256, Hash};

const SOURCE: &str = include_str!("../src/artifacts/simf/contract.simf");

fn oracle_signature(height: u32, price: u64) -> String {
    let mut pair = [0u8; 12];
    pair[..4].copy_from_slice(&height.to_be_bytes());
    pair[4..].copy_from_slice(&price.to_be_bytes());
    sign_digest(1, sha256::Hash::hash(&pair).to_byte_array())
}

fn spend(height: u32, price: u64, locktime: u32, oracle_sig: &str, owner_sig: &str) -> Result<(), common::Failure> {
    let height = height.to_string();
    let price = price.to_string();
    evaluate(
        SOURCE,
        &[("ORACLE_KEY", "@PK1"), ("OWNER_KEY", "@PK2")],
        &[
            ("ORACLE_HEIGHT", &height),
            ("ORACLE_PRICE", &price),
            ("ORACLE_SIGNATURE", oracle_sig),
            ("OWNER_SIGNATURE", owner_sig),
        ],
        Tx { locktime, ..Tx::default() },
    )
}

fn assert_execution_rejection(result: Result<(), common::Failure>) {
    let failure = result.expect_err("policy should reject this spend");
    assert_eq!(failure.stage, "execution", "fixture error, not policy rejection: {failure:?}");
}

#[test]
fn accepts_exact_thresholds_with_both_signatures() {
    let result = spend(1000, 100000, 1000, &oracle_signature(1000, 100000), "@SIG2");
    assert!(result.is_ok(), "unexpected rejection: {result:?}");
}

#[test]
fn accepts_values_above_both_thresholds() {
    assert!(spend(1001, 100001, 1001, &oracle_signature(1001, 100001), "@SIG2").is_ok());
}

#[test]
fn rejects_height_below_minimum_even_when_oracle_signed() {
    assert_execution_rejection(spend(999, 100000, 999, &oracle_signature(999, 100000), "@SIG2"));
}

#[test]
fn rejects_lock_height_that_differs_from_signed_oracle_height() {
    assert_execution_rejection(spend(1000, 100000, 1001, &oracle_signature(1000, 100000), "@SIG2"));
}

#[test]
fn rejects_price_below_target_even_when_oracle_signed() {
    assert_execution_rejection(spend(1000, 99999, 1000, &oracle_signature(1000, 99999), "@SIG2"));
}

#[test]
fn rejects_oracle_signature_for_a_different_ordered_pair() {
    assert_execution_rejection(spend(1001, 100000, 1001, &oracle_signature(1000, 100000), "@SIG2"));
}

#[test]
fn rejects_invalid_oracle_signature() {
    assert_execution_rejection(spend(1000, 100000, 1000, "@INVALID", "@SIG2"));
}

#[test]
fn rejects_invalid_owner_transaction_signature() {
    assert_execution_rejection(spend(1000, 100000, 1000, &oracle_signature(1000, 100000), "@INVALID"));
}

#[test]
fn owner_signature_rejects_a_changed_transaction() {
    let height = "1000";
    let price = "100000";
    let result = evaluate(
        SOURCE,
        &[("ORACLE_KEY", "@PK1"), ("OWNER_KEY", "@PK2")],
        &[
            ("ORACLE_HEIGHT", height),
            ("ORACLE_PRICE", price),
            ("ORACLE_SIGNATURE", &oracle_signature(1000, 100000)),
            ("OWNER_SIGNATURE", "@SIG2"),
        ],
        Tx {
            locktime: 1000,
            mutate_output_after_signing: true,
            ..Tx::default()
        },
    );
    assert_execution_rejection(result);
}
