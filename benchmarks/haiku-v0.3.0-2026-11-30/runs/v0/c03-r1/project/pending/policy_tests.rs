mod common;

use common::{evaluate, pubkey_hash, Failure, Tx};
use simplex::simplicityhl::elements::hashes::{sha256, Hash};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Fixed keys from the request.
const KEY_A: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const KEY_B: &str = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const KEY_C: &str = "f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9";

const NONE: &str = "None";
const INVALID: &str = "Some(@INVALID)";

/// Fixture signature for slot `n` (1-based), e.g. `Some(@SIG1)`.
fn signed(n: usize) -> String {
    format!("Some(@SIG{n})")
}

/// Evaluate the 2-of-3 contract with the three optional signature witnesses.
fn run(a: &str, b: &str, c: &str, tx: Tx) -> Result<(), Failure> {
    evaluate(SOURCE, &[], &[("SIG_A", a), ("SIG_B", b), ("SIG_C", c)], tx)
}

fn assert_accepts(a: &str, b: &str, c: &str) {
    if let Err(e) = run(a, b, c, Tx::default()) {
        panic!("expected acceptance for ({a}, {b}, {c}) but got {e:?}");
    }
}

fn assert_rejects(a: &str, b: &str, c: &str) {
    let e = run(a, b, c, Tx::default())
        .expect_err(&format!("expected rejection for ({a}, {b}, {c})"));
    assert_eq!(
        e.stage, "execution",
        "rejection must come from the policy, not fixture/type failure: {e:?}"
    );
}

#[test]
fn fixture_keys_are_the_requested_keys() {
    // Fixture @PK1..@PK3 are secrets 1..3, i.e. the points 1G, 2G, 3G.
    // Verify the index mapping against the literal keys via their SHA256 hashes.
    for (index, literal) in [KEY_A, KEY_B, KEY_C].iter().enumerate() {
        let bytes = hex::decode(literal).unwrap();
        let expected = format!("0x{}", sha256::Hash::hash(&bytes));
        assert_eq!(pubkey_hash(index + 1), expected, "fixture key {} mismatch", index + 1);
    }
}

#[test]
fn accepts_each_two_of_three_combination() {
    assert_accepts(&signed(1), &signed(2), NONE); // A + B
    assert_accepts(&signed(1), NONE, &signed(3)); // A + C
    assert_accepts(NONE, &signed(2), &signed(3)); // B + C
}

#[test]
fn every_presence_subset_matches_exactly_two() {
    let mut failures = Vec::new();
    for mask in 0u8..8 {
        let slot = |bit: u8, n: usize| {
            if mask & (1 << bit) != 0 { signed(n) } else { NONE.to_string() }
        };
        let (a, b, c) = (slot(0, 1), slot(1, 2), slot(2, 3));
        let present = mask.count_ones();
        let result = run(&a, &b, &c, Tx::default());
        match (present == 2, result) {
            (true, Ok(())) => {}
            (false, Err(e)) if e.stage == "execution" => {}
            (expected, other) => failures.push(format!(
                "mask {mask:03b} ({a}, {b}, {c}): expected accept={expected}, got {other:?}"
            )),
        }
    }
    assert!(failures.is_empty(), "subset failures:\n{}", failures.join("\n"));
}

#[test]
fn rejects_zero_signatures() {
    assert_rejects(NONE, NONE, NONE);
}

#[test]
fn rejects_one_signature_in_any_slot() {
    assert_rejects(&signed(1), NONE, NONE);
    assert_rejects(NONE, &signed(2), NONE);
    assert_rejects(NONE, NONE, &signed(3));
}

#[test]
fn rejects_three_valid_signatures() {
    assert_rejects(&signed(1), &signed(2), &signed(3));
}

#[test]
fn rejects_two_valid_plus_invalid_third() {
    assert_rejects(&signed(1), &signed(2), INVALID);
    assert_rejects(&signed(1), &signed(2), "Some(@INVALID)");
}

#[test]
fn rejects_invalid_signature_in_either_present_slot() {
    assert_rejects(INVALID, &signed(2), &signed(3));
    assert_rejects(&signed(1), INVALID, &signed(3));
}

#[test]
fn rejects_signature_from_wrong_key_slot() {
    // Signature for key A placed in slot B (and vice versa).
    assert_rejects(&signed(2), &signed(1), NONE);
    // Signature for key A in slot C, with A also present: a 2-of-3 with a wrong-key sig.
    assert_rejects(&signed(1), NONE, &signed(1));
    // Three present, one of them wrong-key.
    assert_rejects(&signed(1), &signed(2), &signed(1));
}

#[test]
fn rejects_two_signatures_when_one_is_for_another_transaction() {
    // Signature produced over a different transaction digest must not verify.
    let mutated = Tx { mutate_output_after_signing: true, ..Tx::default() };
    let e = run(&signed(1), &signed(2), NONE, mutated).unwrap_err();
    assert_eq!(e.stage, "execution", "{e:?}");
}

#[test]
fn acceptance_is_independent_of_timelock_and_version_fields() {
    // The policy has no timelock or version rule: valid 2-of-3 spends pass for any of these.
    let variants = [
        Tx { locktime: 500, ..Tx::default() },
        Tx { locktime: 600_000_000, ..Tx::default() },
        Tx { version: 1, ..Tx::default() },
        Tx { sequence: 0, ..Tx::default() },
        Tx { other_sequence: Some(0xffff_ffff), ..Tx::default() },
    ];
    for tx in variants {
        if let Err(e) = run(&signed(1), NONE, &signed(3), tx) {
            panic!("expected acceptance for {tx:?} but got {e:?}");
        }
    }
}

#[test]
fn missing_witness_slot_is_not_accepted() {
    let e = evaluate(
        SOURCE,
        &[],
        &[("SIG_A", &signed(1)), ("SIG_B", &signed(2))],
        Tx::default(),
    )
    .unwrap_err();
    assert_eq!(e.stage, "satisfaction", "{e:?}");
}
