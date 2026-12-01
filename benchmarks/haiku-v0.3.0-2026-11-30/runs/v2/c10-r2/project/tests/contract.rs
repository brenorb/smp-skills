mod common;
use common::{Spend, Tx, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// u256 SimplicityHL literal from 32 raw bytes.
fn lit(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(bytes))
}

/// The 32-byte value whose only nonzero byte is the last one.
fn word(last: u8) -> String {
    let mut b = [0u8; 32];
    b[31] = last;
    lit(&b)
}

fn challenge<'a>(first: &str, second: &str) -> Spend<'a> {
    Spend::new(SOURCE).witness("FIRST", first).witness("SECOND", second)
}

// ---- Rejection tests on the real policy -------------------------------------------------------

#[test]
fn equal_values_are_rejected_even_though_hashes_match() {
    // Identical inputs always have identical SHA-256; only the distinctness check rejects them.
    challenge(&word(1), &word(1)).rejects();
    let all_ff = lit(&[0xff; 32]);
    challenge(&all_ff, &all_ff).rejects();
}

#[test]
fn distinct_values_with_different_hashes_are_rejected() {
    challenge(&word(1), &word(2)).rejects();
    challenge(&word(2), &word(1)).rejects();
    challenge(&word(0), &word(1)).rejects();
    // Differ only in the top byte.
    let mut top = [0u8; 32];
    top[0] = 1;
    challenge(&lit(&top), &word(0)).rejects();
}

#[test]
fn one_bit_difference_is_rejected() {
    let mut other = [0u8; 32];
    other[31] = 1;
    other[15] = 0x80;
    challenge(&word(1), &lit(&other)).rejects();
}

#[test]
fn missing_witness_is_not_accepted() {
    let error = Spend::new(SOURCE).witness("FIRST", &word(1)).run().expect_err("missing SECOND");
    assert_eq!(error.stage, "satisfaction", "unexpected failure: {error:?}");
}

#[test]
fn wrong_length_witness_is_rejected_before_execution() {
    let error = challenge("0x01", &word(2)).run().expect_err("31/1-byte value must not parse as u256");
    assert_eq!(error.stage, "witness", "unexpected failure: {error:?}");
    let error = challenge(&word(1), &format!("{}00", word(2))).run().expect_err("33-byte value");
    assert_eq!(error.stage, "witness", "unexpected failure: {error:?}");
}

#[test]
fn unrelated_transaction_fields_do_not_change_rejection() {
    // The program ignores the transaction; a different spend shape must still reject equal values.
    let other = Tx { version: 1, locktime: 7, ..Default::default() };
    challenge(&word(9), &word(9)).tx(other.clone()).rejects();
    challenge(&word(1), &word(2)).tx(other).rejects();
}

// ---- Acceptance path ---------------------------------------------------------------------------
//
// No practical pair of distinct 32-byte values with equal SHA-256 is known, so the real policy has
// no acceptance case that can be executed here. The two tests below therefore run mutated copies of
// the source. They are NOT the deliverable and only exercise the accepting control flow.

/// Test-only variant: SHA-256 replaced by a constant, so every pair collides. Distinctness is kept.
fn constant_hash_source() -> String {
    SOURCE.replace(
        "jet::sha_256_ctx_8_finalize(ctx)",
        &format!("let _: Ctx8 = ctx; {}", lit(&[0u8; 32])),
    )
}

#[test]
fn control_flow_accepts_distinct_colliding_values() {
    let source = constant_hash_source();
    assert!(source.contains("let _: Ctx8 = ctx;"), "mutation did not apply");
    Spend::new(&source).witness("FIRST", &word(1)).witness("SECOND", &word(2)).accepts();
    Spend::new(&source)
        .witness("FIRST", &lit(&[0xab; 32]))
        .witness("SECOND", &lit(&[0xcd; 32]))
        .accepts();
    // Equal values are still rejected by the distinctness check in the same variant.
    Spend::new(&source).witness("FIRST", &word(5)).witness("SECOND", &word(5)).rejects();
}

/// Test-only variant of `main`: checks that the program's `sha256_32` equals native SHA-256 of the
/// raw 32 bytes, using the fixture's independent `sha256`.
#[test]
fn sha256_32_matches_native_sha256_of_raw_bytes() {
    let head = SOURCE.split("fn main()").next().unwrap();
    let source = format!(
        "{head}fn main() {{\n    let digest: u256 = sha256_32(witness::INPUT);\n    assert!(jet::eq_256(digest, witness::EXPECTED));\n}}\n"
    );
    let input = [0x42u8; 32];
    let expected = sha256(&input);
    Spend::new(&source).witness("INPUT", &lit(&input)).witness("EXPECTED", &lit(&expected)).accepts();

    let other = [0x43u8; 32];
    Spend::new(&source).witness("INPUT", &lit(&other)).witness("EXPECTED", &lit(&expected)).rejects();
}
