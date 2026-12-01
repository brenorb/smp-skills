mod common;
use common::{Spend, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Test-only probe: checks that the in-contract SHA-256 helper equals a given digest.
// DIGEST is replaced with a 64-hex-digit literal before use.
const HASH_PROBE: &str = "
fn sha256_32(bytes: u256) -> u256 {
    let ctx: Ctx8 = jet::sha_256_ctx_8_init();
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_32(ctx, bytes);
    jet::sha_256_ctx_8_finalize(ctx)
}
fn main() {
    let x: u256 = witness::PREIMAGE_1;
    assert!(jet::eq_256(sha256_32(x), 0xDIGEST));
}
";

// Test-only mutant of the contract: compares only the leading digest byte instead of the
// full SHA-256 digest. Used to exercise the accepting path, since no real full-digest
// collision is known. Everything else (distinctness check) is identical to contract.simf.
const TOP_BYTE_MUTANT: &str = "
fn sha256_32(bytes: u256) -> u256 {
    let ctx: Ctx8 = jet::sha_256_ctx_8_init();
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_32(ctx, bytes);
    jet::sha_256_ctx_8_finalize(ctx)
}
fn top_byte(digest: u256) -> u8 {
    let (hi, _): (u128, u128) = <u256>::into(digest);
    let (h64, _): (u64, u64) = <u128>::into(hi);
    jet::leftmost_64_8(h64)
}
fn main() {
    let first: u256 = witness::PREIMAGE_1;
    let second: u256 = witness::PREIMAGE_2;
    match jet::eq_256(first, second) {
        true => panic!(),
        false => (),
    };
    assert!(jet::eq_8(top_byte(sha256_32(first)), top_byte(sha256_32(second))));
}
";

fn word(n: u32) -> [u8; 32] {
    let mut w = [0u8; 32];
    w[28..].copy_from_slice(&n.to_be_bytes());
    w
}

fn lit(w: [u8; 32]) -> String {
    format!("0x{}", hex::encode(w))
}

fn accepts_pair(source: &str, a: [u8; 32], b: [u8; 32]) {
    let (a, b) = (lit(a), lit(b));
    Spend::new(source)
        .witness("PREIMAGE_1", a.as_str())
        .witness("PREIMAGE_2", b.as_str())
        .accepts();
}

fn rejects_pair(source: &str, a: [u8; 32], b: [u8; 32]) {
    let (a, b) = (lit(a), lit(b));
    Spend::new(source)
        .witness("PREIMAGE_1", a.as_str())
        .witness("PREIMAGE_2", b.as_str())
        .rejects();
}

/// Index of the first word whose full SHA-256 digest has a different leading byte than word(0).
fn word_with_other_top_byte() -> u32 {
    let base = sha256(&word(0)[..])[0];
    (1..=256u32)
        .find(|&n| sha256(&word(n)[..])[0] != base)
        .expect("pigeonhole: some word differs in leading byte")
}

/// Two distinct words whose SHA-256 digests share the leading byte (found by pigeonhole search).
/// Their full digests differ, so they are not a real SHA-256 collision.
fn top_byte_collision() -> ([u8; 32], [u8; 32]) {
    let mut seen: Vec<(u8, [u8; 32])> = Vec::new();
    for n in 0..=256u32 {
        let w = word(n);
        let top = sha256(&w[..])[0];
        if let Some((_, prev)) = seen.iter().find(|(t, _)| *t == top) {
            return (*prev, w);
        }
        seen.push((top, w));
    }
    unreachable!("pigeonhole guarantees a collision among 257 words")
}

// ---- Real contract: rejection cases (no real accepting witness pair is known) ----

#[test]
fn rejects_equal_values() {
    for n in [0u32, 1, 2, 12345] {
        rejects_pair(SOURCE, word(n), word(n));
    }
}

#[test]
fn rejects_distinct_values_with_different_digests() {
    rejects_pair(SOURCE, word(0), word(1));
    rejects_pair(SOURCE, word(1), word(0));
    rejects_pair(SOURCE, word(1), word(2));
    let mut all_ff = [0xffu8; 32];
    all_ff[0] = 0x00;
    rejects_pair(SOURCE, word(0), all_ff);
}

#[test]
fn rejects_top_byte_collision_because_full_digests_differ() {
    let (a, b) = top_byte_collision();
    assert_ne!(a, b);
    assert_ne!(sha256(&a[..]), sha256(&b[..]));
    rejects_pair(SOURCE, a, b);
}

#[test]
fn rejects_when_only_one_value_is_a_single_bit_change_of_other() {
    let a = word(0x0100);
    let mut b = a;
    b[31] ^= 1;
    rejects_pair(SOURCE, a, b);
}

// ---- In-contract SHA-256 helper matches the reference digest ----

#[test]
fn in_contract_sha256_matches_reference_digest() {
    let x = word(7);
    let digest = sha256(&x[..]);
    let probe = HASH_PROBE.replace("DIGEST", &hex::encode(digest));
    Spend::new(&probe)
        .witness("PREIMAGE_1", lit(x).as_str())
        .accepts();
    let other = word(8);
    Spend::new(&probe)
        .witness("PREIMAGE_1", lit(other).as_str())
        .rejects();
}

// ---- Test-only mutant: exercises the accepting path with a non-cryptographic collision ----

#[test]
fn mutant_accepts_distinct_values_with_equal_leading_digest_byte() {
    let (a, b) = top_byte_collision();
    accepts_pair(TOP_BYTE_MUTANT, a, b);
}

#[test]
fn mutant_rejects_equal_values_even_with_equal_digest_byte() {
    rejects_pair(TOP_BYTE_MUTANT, word(5), word(5));
}

#[test]
fn mutant_rejects_pair_without_equal_leading_byte() {
    let other = word_with_other_top_byte();
    rejects_pair(TOP_BYTE_MUTANT, word(0), word(other));
}
