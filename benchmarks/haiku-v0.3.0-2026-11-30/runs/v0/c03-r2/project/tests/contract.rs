mod common;
use common::{evaluate, pubkey_hash, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Fixture keys 1, 2, 3 are secrets 1, 2, 3, whose x-only keys are A, B, C.
// The positive tests below only pass if the literals in the contract match
// those fixture keys, so this is checked implicitly by every accept case.
const SIG_A: &str = "Some(@SIG1)";
const SIG_B: &str = "Some(@SIG2)";
const SIG_C: &str = "Some(@SIG3)";
const NONE: &str = "None";
const BAD: &str = "Some(@INVALID)";

fn spend(a: &str, b: &str, c: &str) -> Result<(), common::Failure> {
    evaluate(
        SOURCE,
        &[],
        &[("SIG_A", a), ("SIG_B", b), ("SIG_C", c)],
        Tx::default(),
    )
}

fn accept(a: &str, b: &str, c: &str) {
    if let Err(e) = spend(a, b, c) {
        panic!("expected accept for ({a}, {b}, {c}): {e:?}");
    }
}

fn reject(a: &str, b: &str, c: &str) {
    let result = spend(a, b, c);
    let error = result.expect_err(&format!("expected reject for ({a}, {b}, {c})"));
    assert_eq!(
        error.stage, "execution",
        "unexpected fixture/type failure for ({a}, {b}, {c}): {error:?}"
    );
}

#[test]
fn fixture_keys_1_2_3_are_the_literal_keys_a_b_c() {
    use simplex::simplicityhl::elements::hashes::sha256;
    let literals = [
        "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798", // A
        "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5", // B
        "f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9", // C
    ];
    for (i, literal) in literals.iter().enumerate() {
        let key = hex::decode(literal).unwrap();
        let expected = format!("0x{}", sha256::Hash::hash(&key));
        assert_eq!(pubkey_hash(i + 1), expected, "fixture key {} != literal", i + 1);
    }
}

#[test]
fn accepts_exactly_two_valid_signatures() {
    accept(SIG_A, SIG_B, NONE);
    accept(SIG_A, NONE, SIG_C);
    accept(NONE, SIG_B, SIG_C);
}

#[test]
fn rejects_zero_signatures() {
    reject(NONE, NONE, NONE);
}

#[test]
fn rejects_one_signature_in_each_slot() {
    reject(SIG_A, NONE, NONE);
    reject(NONE, SIG_B, NONE);
    reject(NONE, NONE, SIG_C);
}

#[test]
fn rejects_three_valid_signatures() {
    reject(SIG_A, SIG_B, SIG_C);
}

#[test]
fn rejects_two_valid_plus_invalid_third() {
    reject(SIG_A, SIG_B, BAD);
    reject(SIG_A, BAD, SIG_C);
    reject(BAD, SIG_B, SIG_C);
}

#[test]
fn rejects_one_valid_plus_invalid() {
    reject(SIG_A, BAD, NONE);
    reject(NONE, BAD, SIG_C);
}

#[test]
fn rejects_two_invalid() {
    reject(BAD, BAD, NONE);
}

#[test]
fn rejects_signature_in_wrong_slot() {
    // Key B's signature presented in slot A: invalid for key A.
    reject("Some(@SIG2)", SIG_B, NONE);
    // Key A's signature presented in slot C, with B valid.
    reject(NONE, SIG_B, "Some(@SIG1)");
}

#[test]
fn exhaustive_presence_subsets_with_valid_signatures() {
    // For each presence pattern, accept iff exactly two are present.
    for mask in 0u8..8 {
        let slot = |bit: u8, sig: &'static str| if mask & (1 << bit) != 0 { sig } else { NONE };
        let (a, b, c) = (slot(0, SIG_A), slot(1, SIG_B), slot(2, SIG_C));
        let count = mask.count_ones();
        if count == 2 {
            accept(a, b, c);
        } else {
            reject(a, b, c);
        }
    }
}

#[test]
fn rejects_valid_signatures_when_transaction_changes_after_signing() {
    // Signatures cover the native full-transaction digest; altering an output
    // after signing must invalidate them.
    let tampered = Tx {
        mutate_output_after_signing: true,
        ..Tx::default()
    };
    let result = evaluate(
        SOURCE,
        &[],
        &[("SIG_A", SIG_A), ("SIG_B", SIG_B), ("SIG_C", NONE)],
        tampered,
    );
    let error = result.expect_err("tampered transaction must reject");
    assert_eq!(error.stage, "execution", "{error:?}");
}

#[test]
fn accepts_two_valid_signatures_with_nondefault_locktime_and_version() {
    // The policy does not inspect locktime or version; only signature count matters.
    let tx = Tx {
        locktime: 0,
        version: 1,
        ..Tx::default()
    };
    let result = evaluate(
        SOURCE,
        &[],
        &[("SIG_A", SIG_A), ("SIG_B", NONE), ("SIG_C", SIG_C)],
        tx,
    );
    assert!(result.is_ok(), "{result:?}");
}
