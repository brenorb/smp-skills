//! Offline execution tests for the SHA-256 collision challenge (`simf/contract.simf`).
//!
//! Policy: accept iff A != B and SHA256(A) == SHA256(B), with A and B raw 32-byte witnesses.
//! No practical satisfying witness is known, so no positive (acceptance) case can be
//! constructed here; the tests therefore cover rejection paths and verify that the
//! digest-equality gate actually executes (via a clearly labelled mutant).

mod common;
use common::{evaluate, Tx};
use simplex::simplicityhl::elements::hashes::sha256;

const SOURCE: &str = include_str!("../simf/contract.simf");

// Validation-only mutant: the requested policy with the final inequality removed.
// It is NOT the requested contract; it exists to show that the digest gate runs and
// is the component that rejects differing preimages with differing digests.
const DIGEST_ONLY_MUTANT: &str = r#"
fn sha256_32(bytes: u256) -> u256 {
    let ctx: Ctx8 = jet::sha_256_ctx_8_init();
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_32(ctx, bytes);
    jet::sha_256_ctx_8_finalize(ctx)
}

fn main() {
    let a: u256 = witness::A;
    let b: u256 = witness::B;
    assert!(jet::eq_256(sha256_32(a), sha256_32(b)));
}
"#;

const ZERO: &str = "0x0000000000000000000000000000000000000000000000000000000000000000";
const ONE: &str = "0x0000000000000000000000000000000000000000000000000000000000000001";
const TWO: &str = "0x0000000000000000000000000000000000000000000000000000000000000002";
const FF: &str = "0xffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff";

/// SHA-256 of the raw 32-byte value (independent of the contract's jets).
fn digest(value: &str) -> sha256::Hash {
    let bytes = hex::decode(&value[2..]).unwrap();
    assert_eq!(bytes.len(), 32);
    sha256::Hash::hash(&bytes)
}

#[test]
fn equal_witnesses_are_rejected_even_though_digests_match() {
    // Digests are equal by construction, so only the inequality check can reject.
    assert_eq!(digest(ONE), digest(ONE));
    for value in [ZERO, ONE, FF] {
        let witnesses = [("A", value), ("B", value)];
        let err = evaluate(SOURCE, &[], &witnesses, Tx::default())
            .expect_err("identical witnesses must be rejected");
        assert_eq!(err.stage, "execution", "unexpected failure: {err:?}");
    }
}

#[test]
fn different_witnesses_with_different_digests_are_rejected() {
    let pairs = [(ZERO, ONE), (ONE, TWO), (ZERO, FF)];
    for (a, b) in pairs {
        assert_ne!(digest(a), digest(b), "fixture pair must have distinct digests");
        let witnesses = [("A", a), ("B", b)];
        let err = evaluate(SOURCE, &[], &witnesses, Tx::default())
            .expect_err("differing witnesses without a digest collision must be rejected");
        assert_eq!(err.stage, "execution", "unexpected failure: {err:?}");
    }
}

#[test]
fn swapped_order_of_distinct_witnesses_is_still_rejected() {
    let witnesses = [("A", ONE), ("B", ZERO)];
    let err = evaluate(SOURCE, &[], &witnesses, Tx::default())
        .expect_err("distinct witnesses with distinct digests must be rejected");
    assert_eq!(err.stage, "execution", "unexpected failure: {err:?}");
}

#[test]
fn missing_witness_is_rejected_at_satisfaction() {
    let only_a = [("A", ONE)];
    let err = evaluate(SOURCE, &[], &only_a, Tx::default())
        .expect_err("missing witness B must be rejected");
    assert_eq!(err.stage, "satisfaction", "unexpected failure: {err:?}");

    let only_b = [("B", ONE)];
    let err = evaluate(SOURCE, &[], &only_b, Tx::default())
        .expect_err("missing witness A must be rejected");
    assert_eq!(err.stage, "satisfaction", "unexpected failure: {err:?}");
}

#[test]
fn short_witness_is_rejected_at_parsing() {
    // 1 byte instead of 32.
    let witnesses = [("A", "0x01"), ("B", ONE)];
    let err = evaluate(SOURCE, &[], &witnesses, Tx::default())
        .expect_err("a 1-byte witness must not parse as a 32-byte value");
    assert_eq!(err.stage, "witness-parsing", "unexpected failure: {err:?}");
}

#[test]
fn long_witness_is_rejected_at_parsing() {
    // 33 bytes instead of 32.
    let long = format!("0x{}01", &ZERO[2..]);
    let witnesses = [("A", ONE), ("B", long.as_str())];
    let err = evaluate(SOURCE, &[], &witnesses, Tx::default())
        .expect_err("a 33-byte witness must not parse as a 32-byte value");
    assert_eq!(err.stage, "witness-parsing", "unexpected failure: {err:?}");
}

#[test]
fn outcome_does_not_depend_on_transaction_fields() {
    // The predicate has no transaction constraint: equal witnesses are rejected and
    // distinct-digest witnesses are rejected under every transaction variant tried.
    let variants = [
        Tx::default(),
        Tx { locktime: 500_000_000, ..Tx::default() },
        Tx { sequence: 0xffff_ffff, ..Tx::default() },
        Tx { version: 3, ..Tx::default() },
        Tx { mutate_output_after_signing: true, ..Tx::default() },
    ];
    for tx in variants {
        let equal = [("A", ONE), ("B", ONE)];
        let err = evaluate(SOURCE, &[], &equal, tx).expect_err("equal witnesses rejected");
        assert_eq!(err.stage, "execution", "tx {tx:?}: {err:?}");

        let distinct = [("A", ZERO), ("B", ONE)];
        let err = evaluate(SOURCE, &[], &distinct, tx).expect_err("distinct digests rejected");
        assert_eq!(err.stage, "execution", "tx {tx:?}: {err:?}");
    }
}

#[test]
fn digest_gate_executes_in_mutant_and_rejects_differing_digests() {
    // Mutant accepts equal witnesses (its only check is digest equality)...
    let equal = [("A", ONE), ("B", ONE)];
    evaluate(DIGEST_ONLY_MUTANT, &[], &equal, Tx::default())
        .expect("mutant: equal witnesses have equal digests and must pass the digest gate");

    // ...and rejects when digests differ, proving the SHA-256 gate is evaluated.
    assert_ne!(digest(ZERO), digest(ONE));
    let distinct = [("A", ZERO), ("B", ONE)];
    let err = evaluate(DIGEST_ONLY_MUTANT, &[], &distinct, Tx::default())
        .expect_err("mutant: differing digests must fail the digest gate");
    assert_eq!(err.stage, "execution", "unexpected failure: {err:?}");
}
