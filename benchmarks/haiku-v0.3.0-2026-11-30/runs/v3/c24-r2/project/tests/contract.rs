//! Execution tests for simf/contract.simf (hash-based signature verifier).
//! Signatures are produced by an independent Rust model of the request's conventions, so the
//! contract's execution is checked against that model. Stateless acceptance is NOT tested here:
//! its forest indices are derived from F, which hashes expected_root, so no honest vector can be
//! built without a hash fixed point (see report).
mod common;
use common::{Spend, sha256};

const SRC: &str = include_str!("../simf/contract.simf");
const SEED: u128 = 0x5f3a9c210d4e7b68a1c03e5d9f724b10;
const UNSEL: u128 = 0x9e1d4c7b2a05f83b6d2e91c4a7f05e38;
const R: [u8; 32] = [0x33; 32];
const MSG: [u8; 32] = [0x44; 32];

macro_rules! sha {
    ($($x:expr),* $(,)?) => {{
        let mut buf: Vec<u8> = Vec::new();
        $( buf.extend_from_slice(&$x); )*
        sha256(&buf)
    }};
}

fn trunc(d: [u8; 32]) -> u128 {
    u128::from_be_bytes(d[..16].try_into().unwrap())
}

// P = E16(seed) || 48 zero bytes.
fn pb(seed: u128) -> Vec<u8> {
    let mut v = seed.to_be_bytes().to_vec();
    v.extend([0u8; 48]);
    v
}

// A(L, 0, tl, ty, u, v, w), 32 bytes.
fn addr(l: u32, tl: u32, ty: u32, u: u32, v: u32, w: u32) -> Vec<u8> {
    let mut a = Vec::new();
    a.extend(l.to_be_bytes());
    a.extend([0u8; 4]);
    a.extend((tl as u64).to_be_bytes());
    a.extend(ty.to_be_bytes());
    a.extend(u.to_be_bytes());
    a.extend(v.to_be_bytes());
    a.extend(w.to_be_bytes());
    a
}

fn hx(b: &[u8]) -> String {
    format!("0x{}", hex::encode(b))
}

fn digits(d: u128) -> Vec<u8> {
    (0..64u32).map(|j| ((d >> (126 - 2 * j)) & 3) as u8).collect()
}

fn dsum(d: u128) -> u32 {
    digits(d).iter().map(|&x| x as u32).sum()
}

// Chain step t (L = 0, tree address (0, tl)).
fn step(seed: u128, tl: u32, c: u32, q: u32, j: u32, t: u32, x: u128) -> u128 {
    trunc(sha!(pb(seed), addr(0, tl, c, q, j, t), x.to_be_bytes()))
}

// Public chain end: steps t = 0..2.
fn chain_full(seed: u128, tl: u32, c: u32, q: u32, j: u32, sk: u128) -> u128 {
    (0..3u32).fold(sk, |x, t| step(seed, tl, c, q, j, t, x))
}

// Signature value: steps t = 0..d-1.
fn chain_part(seed: u128, tl: u32, c: u32, q: u32, j: u32, d: u8, sk: u128) -> u128 {
    (0..d as u32).fold(sk, |x, t| step(seed, tl, c, q, j, t, x))
}

fn ots_leaf(seed: u128, tl: u32, p: u32, q: u32, xs: &[u128]) -> u128 {
    let mut m = pb(seed);
    m.extend(addr(0, tl, p, q, 0, 0));
    for x in xs {
        m.extend(x.to_be_bytes());
    }
    trunc(sha256(&m))
}

fn sks(seed: u128) -> Vec<u128> {
    (0..64u32).map(|j| trunc(sha!(seed.to_be_bytes(), j.to_be_bytes()))).collect()
}

struct Built {
    proof: String,
    expected: u128,
}

// Honest stateful proof: leaf from keys, path with the request's h/right rule, grinded counter C.
fn build_stateful(seed: u128, q: u32, path: &[u128], unsel: u128, r: [u8; 32], msg: [u8; 32]) -> Built {
    let sk = sks(seed);
    let pk: Vec<u128> = (0..64u32).map(|j| chain_full(seed, 0, 0, q, j, sk[j as usize])).collect();
    let leaf = ots_leaf(seed, 0, 1, q, &pk);

    let (mut v, mut h, mut right) = if q == 207 { (leaf, 1u32, true) } else { (leaf, 207u32.wrapping_sub(q), false) };
    for &b in path {
        let (l, rn) = if right { (b, v) } else { (v, b) };
        v = trunc(sha!(pb(seed), addr(0, 0, 2, 0, h, 0), l.to_be_bytes(), rn.to_be_bytes()));
        h = h.wrapping_add(1);
        right = true;
    }
    let expected = trunc(sha!(pb(seed), addr(0, 0, 16, 0, 0, 0), v.to_be_bytes(), unsel.to_be_bytes()));

    let d0 = trunc(sha!(addr(0, 0, 4, 0, 0, 0), r, seed.to_be_bytes(), expected.to_be_bytes(), msg));
    let mut c: u32 = 0;
    let d1 = loop {
        let d1 = trunc(sha!(addr(0, 0, 3, q, 0, 0), seed.to_be_bytes(), d0.to_be_bytes(), c.to_be_bytes()));
        if dsum(d1) == 140 {
            break d1;
        }
        c += 1;
    };
    let dg = digits(d1);
    let s: Vec<u128> = (0..64usize).map(|j| chain_part(seed, 0, 0, q, j as u32, dg[j], sk[j])).collect();
    let s_lit = s.iter().map(|x| hx(&x.to_be_bytes())).collect::<Vec<_>>().join(", ");
    let path_lit = if path.is_empty() {
        "list![]".to_string()
    } else {
        format!("list![{}]", path.iter().map(|x| hx(&x.to_be_bytes())).collect::<Vec<_>>().join(", "))
    };
    let ots = format!("({}, {}, [{}])", hx(&r), c, s_lit);
    let stateful = format!("Left(({}, {}, {}))", ots, path_lit, q);
    let proof = format!(
        "({}, ({}, {}), {}, {})",
        hx(&msg),
        hx(&seed.to_be_bytes()),
        hx(&expected.to_be_bytes()),
        stateful,
        hx(&unsel.to_be_bytes())
    );
    Built { proof, expected }
}

fn mutate(p: &str, from: u128, to: u128) -> String {
    p.replace(&hx(&from.to_be_bytes()), &hx(&to.to_be_bytes()))
}

#[test]
fn stateful_empty_path_accepts() {
    let b = build_stateful(SEED, 0, &[], UNSEL, R, MSG);
    Spend::new(SRC).witness("PROOF", &b.proof).accepts();
}

#[test]
fn stateful_two_sibling_path_accepts() {
    let path = [0x1111_2222_3333_4444_5555_6666_7777_8888u128, 0x9999_aaaa_bbbb_cccc_dddd_eeee_ffff_0001u128];
    let b = build_stateful(SEED, 5, &path, UNSEL, R, MSG);
    Spend::new(SRC).witness("PROOF", &b.proof).accepts();
}

#[test]
fn stateful_q207_one_sibling_accepts() {
    let path = [0x0abc_def0_1234_5678_9abc_def0_1234_5678u128];
    let b = build_stateful(SEED, 207, &path, UNSEL, R, MSG);
    Spend::new(SRC).witness("PROOF", &b.proof).accepts();
}

#[test]
fn stateful_rejects_wrong_unselected_root() {
    let b = build_stateful(SEED, 5, &[0x1111_2222_3333_4444_5555_6666_7777_8888u128, 0x9999_aaaa_bbbb_cccc_dddd_eeee_ffff_0001u128], UNSEL, R, MSG);
    Spend::new(SRC).witness("PROOF", &mutate(&b.proof, UNSEL, UNSEL ^ 1)).rejects();
}

#[test]
fn stateful_rejects_wrong_expected_root() {
    let b = build_stateful(SEED, 5, &[0x1111_2222_3333_4444_5555_6666_7777_8888u128, 0x9999_aaaa_bbbb_cccc_dddd_eeee_ffff_0001u128], UNSEL, R, MSG);
    Spend::new(SRC).witness("PROOF", &mutate(&b.proof, b.expected, b.expected ^ 1)).rejects();
}

#[test]
fn stateful_rejects_wrong_path_sibling() {
    let b = build_stateful(SEED, 5, &[0x1111_2222_3333_4444_5555_6666_7777_8888u128, 0x9999_aaaa_bbbb_cccc_dddd_eeee_ffff_0001u128], UNSEL, R, MSG);
    Spend::new(SRC).witness("PROOF", &mutate(&b.proof, 0x1111_2222_3333_4444_5555_6666_7777_8888u128, 0x1111_2222_3333_4444_5555_6666_7777_8889u128)).rejects();
}

#[test]
fn stateful_rejects_wrong_seed() {
    let b = build_stateful(SEED, 5, &[0x1111_2222_3333_4444_5555_6666_7777_8888u128], UNSEL, R, MSG);
    Spend::new(SRC).witness("PROOF", &mutate(&b.proof, SEED, SEED ^ 1)).rejects();
}

// Changing the digest changes D0 and so the digit sum; the grinded signature must fail.
#[test]
fn stateful_rejects_changed_message_digest() {
    let b = build_stateful(SEED, 0, &[], UNSEL, R, MSG);
    let p = b.proof.replace(&hx(&MSG), &hx(&[0x45u8; 32]));
    Spend::new(SRC).witness("PROOF", &p).rejects();
}

#[test]
fn stateful_rejects_changed_randomness() {
    let b = build_stateful(SEED, 0, &[], UNSEL, R, MSG);
    let p = b.proof.replace(&hx(&R), &hx(&[0x34u8; 32]));
    Spend::new(SRC).witness("PROOF", &p).rejects();
}

// Random-looking stateless proof (all zero): the F-derived index i_5 must be zero, and the
// digit-sum/root checks also fail, so the program rejects.
#[test]
fn stateless_zero_proof_rejects() {
    let z = |n: usize| format!("0x{}", "00".repeat(n));
    let f = format!("({}, [{}])", z(16), vec![z(16); 22].join(", "));
    let l = format!("(({}, 0, [{}]), [{}])", z(32), vec![z(16); 64].join(", "), vec![z(16); 12].join(", "));
    let fs = format!("({}, ([{f}, {f}, {f}, {f}], [{f}]))", z(32));
    let proof = format!("({}, ({}, {}), Right(({}, [{l}, {l}])), {})", z(32), z(16), z(16), fs, z(16));
    Spend::new(SRC).witness("PROOF", &proof).rejects();
}
