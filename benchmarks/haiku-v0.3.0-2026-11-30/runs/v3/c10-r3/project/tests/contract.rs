mod common;
use common::{Input, Spend, Tx, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// The 32-byte value whose last byte is `n`.
fn word(n: u8) -> [u8; 32] {
    let mut bytes = [0u8; 32];
    bytes[31] = n;
    bytes
}

/// SimplicityHL literal for a 32-byte value.
fn lit(bytes: [u8; 32]) -> String {
    format!("0x{}", hex::encode(bytes))
}

/// The real contract with the two witnesses set.
fn pair(first: [u8; 32], second: [u8; 32]) -> Spend<'static> {
    Spend::new(SOURCE).witness("FIRST", &lit(first)).witness("SECOND", &lit(second))
}

// ---------------------------------------------------------------------------
// Harness sanity: the reference hash used by the variant tests is real SHA-256.
// ---------------------------------------------------------------------------

#[test]
fn reference_sha256_matches_known_vector() {
    // SHA-256 of 32 zero bytes.
    assert_eq!(
        hex::encode(sha256(&[0u8; 32])),
        "66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925"
    );
}

// ---------------------------------------------------------------------------
// Rejections of the real contract.
// No accepting witness pair is known, so the real program has no acceptance
// test: a valid pair would be a SHA-256 collision on distinct 32-byte inputs.
// ---------------------------------------------------------------------------

#[test]
fn identical_witnesses_rejected() {
    // Equal hashes, but the values are not different.
    pair(word(1), word(1)).rejects();
    pair(word(0), word(0)).rejects();
    pair([0xff; 32], [0xff; 32]).rejects();
}

#[test]
fn distinct_witnesses_with_different_hashes_rejected() {
    pair(word(1), word(2)).rejects();
    pair(word(2), word(1)).rejects();
    pair(word(0), word(1)).rejects();
    pair([0u8; 32], [0xff; 32]).rejects();
}

#[test]
fn single_bit_difference_rejected() {
    // Differ in the first and last bit: distinct, but hashes differ.
    let mut flipped_first = word(0x42);
    flipped_first[0] ^= 0x80;
    pair(word(0x42), flipped_first).rejects();
    let mut flipped_last = word(0x42);
    flipped_last[31] ^= 0x01;
    pair(word(0x42), flipped_last).rejects();
}

#[test]
fn transaction_fields_do_not_change_the_outcome() {
    let txs = [
        Tx::default(),
        Tx::locktime(500_000_001),
        Tx::sequence(0),
        Tx { version: 1, ..Default::default() },
        Tx { outputs: vec![common::Output::fee(5)], ..Default::default() },
        Tx {
            inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
            index: 1,
            ..Default::default()
        },
    ];
    for tx in txs {
        // Rejected on the equal pair and on the unequal-hash pair under every transaction.
        pair(word(5), word(5)).tx(tx.clone()).rejects();
        pair(word(1), word(2)).tx(tx).rejects();
    }
}

#[test]
fn missing_witness_stops_at_satisfaction() {
    let failure = Spend::new(SOURCE).witness("FIRST", &lit(word(1))).run().expect_err("must fail");
    assert_eq!(failure.stage, "satisfaction", "unexpected stage: {}", failure.message);
}

#[test]
fn wrong_length_witness_is_a_witness_error() {
    let short = format!("0x{}", hex::encode([7u8; 31]));
    let failure = Spend::new(SOURCE)
        .witness("FIRST", &short)
        .witness("SECOND", &lit(word(2)))
        .run()
        .expect_err("must fail");
    assert_eq!(failure.stage, "witness", "unexpected stage: {}", failure.message);
}

#[test]
fn unknown_witness_name_is_a_witness_error() {
    let failure = pair(word(1), word(2)).witness("EXTRA", &lit(word(3))).run().expect_err("must fail");
    assert_eq!(failure.stage, "witness", "unexpected stage: {}", failure.message);
}

// ---------------------------------------------------------------------------
// Positive-path wiring check (variant, NOT the requested policy).
// The real contract's acceptance needs a SHA-256 collision, which is unknown.
// This variant replaces only the final hash-equality line with equality to a
// fixed digest of FIRST. It checks that: the in-program SHA-256 gadget equals
// SHA-256 over the raw 32 bytes, the distinctness check lets distinct values
// through, and the program accepts when both conditions hold.
// ---------------------------------------------------------------------------

fn variant_against_digest_of_word7() -> String {
    let real = "assert!(jet::eq_256(sha256_32(first), sha256_32(second)));";
    assert!(SOURCE.contains(real), "replacement target missing from the contract");
    let expected = lit(sha256(&word(7)));
    SOURCE.replace(real, &format!("assert!(jet::eq_256(sha256_32(first), {expected}));"))
}

#[test]
fn variant_accepts_distinct_value_with_matching_digest() {
    let variant = variant_against_digest_of_word7();
    Spend::new(&variant).witness("FIRST", &lit(word(7))).witness("SECOND", &lit(word(8))).accepts();
}

#[test]
fn variant_rejects_when_digest_differs() {
    let variant = variant_against_digest_of_word7();
    Spend::new(&variant).witness("FIRST", &lit(word(8))).witness("SECOND", &lit(word(7))).rejects();
}

#[test]
fn variant_rejects_identical_values_even_with_matching_digest() {
    let variant = variant_against_digest_of_word7();
    Spend::new(&variant).witness("FIRST", &lit(word(7))).witness("SECOND", &lit(word(7))).rejects();
}
