mod common;
use common::{Spend, sha256};
use std::sync::OnceLock;

const SOURCE: &str = include_str!("../simf/contract.simf");
const SEED: u128 = 0x0123_4567_89ab_cdef_fedc_ba98_7654_3210;
const U: u128 = 0x1111_2222_3333_4444_5555_6666_7777_8888;
const HI: u128 = 0xAAAA_AAAA_AAAA_AAAA_AAAA_AAAA_AAAA_AAAA;
const LO: u128 = 0x5555_5555_5555_5555_5555_5555_5555_5555;

// ---- signer-side model (independent of the SimplicityHL code) ----

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

fn trunc(buf: &[u8]) -> u128 {
    let d = sha256(buf);
    u128::from_be_bytes(d[..16].try_into().unwrap())
}

fn addr(l: u32, th: u32, tl: u64, ty: u32, u: u32, v: u32, w: u32) -> Vec<u8> {
    cat(&[
        &l.to_be_bytes(),
        &th.to_be_bytes(),
        &tl.to_be_bytes(),
        &ty.to_be_bytes(),
        &u.to_be_bytes(),
        &v.to_be_bytes(),
        &w.to_be_bytes(),
    ])
}

// H(P || a || E16(x_0) || ...), with P = E16(seed) || 48 zero bytes.
fn node(seed: u128, a: &[u8], xs: &[u128]) -> u128 {
    let mut buf = seed.to_be_bytes().to_vec();
    buf.extend_from_slice(&[0u8; 48]);
    buf.extend_from_slice(a);
    for x in xs {
        buf.extend_from_slice(&x.to_be_bytes());
    }
    trunc(&buf)
}

fn secret(tag: u32, a: u64, b: u64, j: u32) -> u128 {
    let buf = cat(&[b"sk", &tag.to_be_bytes(), &a.to_be_bytes(), &b.to_be_bytes(), &j.to_be_bytes()]);
    trunc(&buf)
}

fn chain(seed: u128, l: u32, th: u32, tl: u64, c: u32, q: u32, j: u32, t: u32, x: u128) -> u128 {
    node(seed, &addr(l, th, tl, c, q, j, t), &[x])
}

fn pk_leaf(seed: u128, sk: &[u128; 64], l: u32, th: u32, tl: u64, c: u32, p: u32, q: u32) -> u128 {
    let mut ends = [0u128; 64];
    for j in 0..64 {
        let mut x = sk[j];
        for t in 0..3u32 {
            x = chain(seed, l, th, tl, c, q, j as u32, t, x);
        }
        ends[j] = x;
    }
    node(seed, &addr(l, th, tl, p, q, 0, 0), &ends)
}

fn partial(seed: u128, sk: &[u128; 64], d: &[u8; 64], l: u32, th: u32, tl: u64, c: u32, q: u32) -> [u128; 64] {
    let mut out = [0u128; 64];
    for j in 0..64 {
        let mut x = sk[j];
        for t in 0..d[j] as u32 {
            x = chain(seed, l, th, tl, c, q, j as u32, t, x);
        }
        out[j] = x;
    }
    out
}

fn digits(d: u128) -> [u8; 64] {
    let mut o = [0u8; 64];
    for j in 0..64u32 {
        o[j as usize] = ((d >> (126 - 2 * j)) & 3) as u8;
    }
    o
}

fn dsum(d: u128) -> u32 {
    2 * (d & HI).count_ones() + (d & LO).count_ones()
}

fn grind(f: impl Fn(u32) -> u128) -> (u32, u128) {
    let mut c = 0u32;
    loop {
        let d = f(c);
        if dsum(d) == 140 {
            return (c, d);
        }
        c += 1;
    }
}

fn bits(f: &[u8; 32], shift: u32, width: u32) -> u32 {
    let mut v = 0u32;
    for k in (0..width).rev() {
        let b = shift + k;
        let byte = f[31 - (b / 8) as usize];
        v = v * 2 + ((byte >> (b % 8)) & 1) as u32;
    }
    v
}

// Walk one authentication path: sibling r is numbered from 1.
fn walk(seed: u128, l: u32, tl: u64, ty: u32, u: u32, leaf: u128, i0: u32, sibs: &[u128]) -> u128 {
    let mut v = leaf;
    let mut i = i0;
    for (k, b) in sibs.iter().enumerate() {
        let r = (k + 1) as u32;
        let (le, ri) = if i % 2 == 0 { (v, *b) } else { (*b, v) };
        i >>= 1;
        v = node(seed, &addr(l, 0, tl, ty, u, r, i), &[le, ri]);
    }
    v
}

fn hexs(b: &[u8]) -> String {
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

fn u128s(xs: &[u128]) -> String {
    xs.iter().map(|x| format!("0x{:032x}", x)).collect::<Vec<_>>().join(", ")
}

// ---- stateful signer ----

fn sk_sf(q: u32) -> [u128; 64] {
    std::array::from_fn(|j| secret(1, q as u64, 0, j as u32))
}

#[derive(Clone)]
struct Sf {
    e: u128,
    r: [u8; 32],
    c: u32,
    s: [u128; 64],
    path: Vec<u128>,
    q: u32,
}

fn sf_root(seed: u128, leaf: u128, q: u32, path: &[u128]) -> u128 {
    let (mut h, mut right) = if q == 207 { (1u32, true) } else { (207u32.wrapping_sub(q), false) };
    let mut v = leaf;
    for b in path {
        let (le, ri) = if right { (*b, v) } else { (v, *b) };
        v = node(seed, &addr(0, 0, 0, 2, 0, h, 0), &[le, ri]);
        h = h.wrapping_add(1);
        right = true;
    }
    v
}

fn sign_sf(digest: &[u8; 32], q: u32, path: Vec<u128>) -> Sf {
    let leaf = pk_leaf(SEED, &sk_sf(q), 0, 0, 0, 0, 1, q);
    let sel = sf_root(SEED, leaf, q, &path);
    let e = node(SEED, &addr(0, 0, 0, 16, 0, 0, 0), &[sel, U]);
    let r: [u8; 32] = sha256(&cat(&[b"rnd", &q.to_be_bytes()]));
    let d0 = trunc(&cat(&[&addr(0, 0, 0, 4, 0, 0, 0), &r, &SEED.to_be_bytes(), &e.to_be_bytes(), digest]));
    let (c, d1) = grind(|c| {
        trunc(&cat(&[&addr(0, 0, 0, 3, q, 0, 0), &SEED.to_be_bytes(), &d0.to_be_bytes(), &c.to_be_bytes()]))
    });
    let s = partial(SEED, &sk_sf(q), &digits(d1), 0, 0, 0, 0, q);
    Sf { e, r, c, s, path, q }
}

fn sf_lit(digest: &[u8; 32], seed: u128, e: u128, u: u128, sg: &Sf) -> String {
    format!(
        "(0x{}, (0x{:032x}, 0x{:032x}), Left(((0x{}, {}, [{}]), list![{}], {})), 0x{:032x})",
        hexs(digest),
        seed,
        e,
        hexs(&sg.r),
        sg.c,
        u128s(&sg.s),
        u128s(&sg.path),
        sg.q,
        u
    )
}

// ---- stateless signer ----

// Upper layer (L=1, T=0): fixed 4096-leaf tree of one-time keys, built once.
fn sk_up(q: u32) -> [u128; 64] {
    std::array::from_fn(|j| secret(2, q as u64, 1, j as u32))
}

fn upper() -> &'static Vec<Vec<u128>> {
    static T: OnceLock<Vec<Vec<u128>>> = OnceLock::new();
    T.get_or_init(|| {
        let leaves: Vec<u128> = (0..4096u32).map(|q| pk_leaf(SEED, &sk_up(q), 1, 0, 0, 10, 11, q)).collect();
        let mut levels = vec![leaves];
        for r in 1..=12u32 {
            let next: Vec<u128> = {
                let prev = levels.last().unwrap();
                (0..prev.len() / 2)
                    .map(|k| node(SEED, &addr(1, 0, 0, 12, 0, r, k as u32), &[prev[2 * k], prev[2 * k + 1]]))
                    .collect()
            };
            levels.push(next);
        }
        levels
    })
}

#[derive(Clone)]
struct Lay {
    c: u32,
    s: [u128; 64],
    path: [u128; 12],
}

#[derive(Clone)]
struct Sl {
    e: u128,
    r: [u8; 32],
    i5: u32,
    parts: [(u128, [u128; 22]); 5],
    layers: [Lay; 2],
}

fn sign_sl(digest: &[u8; 32], force_r: Option<[u8; 32]>) -> Sl {
    let lv = upper();
    let r1 = lv[12][0];
    let e = node(SEED, &addr(0, 0, 0, 16, 0, 0, 0), &[U, r1]);
    let fdig = |r: &[u8; 32]| -> [u8; 32] {
        sha256(&cat(&[&addr(0, 0, 0, 14, 0, 0, 0), r, &SEED.to_be_bytes(), &e.to_be_bytes(), digest]))
    };
    let (r, f) = match force_r {
        Some(x) => (x, fdig(&x)),
        None => {
            let mut k: u64 = 0;
            loop {
                let mut x = [0u8; 32];
                x[24..].copy_from_slice(&k.to_be_bytes());
                let f = fdig(&x);
                if bits(&f, 124, 22) == 0 {
                    break (x, f);
                }
                k += 1;
            }
        }
    };
    let i: [u32; 5] = [
        bits(&f, 234, 22),
        bits(&f, 212, 22),
        bits(&f, 190, 22),
        bits(&f, 168, 22),
        bits(&f, 146, 22),
    ];
    let i5 = bits(&f, 124, 22);
    let b = bits(&f, 96, 32);
    let z = (b << 4) >> 8;
    let zz = z as u64;
    let q0 = z & 0x0fff;
    let t = z >> 12;

    let parts: [(u128, [u128; 22]); 5] = std::array::from_fn(|j| {
        (
            secret(3, j as u64, 0, 0),
            std::array::from_fn(|r| secret(4, j as u64, r as u64, 0)),
        )
    });
    let roots: Vec<u128> = (0..5)
        .map(|j| {
            let leaf = node(SEED, &addr(0, 0, zz, 6, j as u32, 0, i[j]), &[parts[j].0]);
            walk(SEED, 0, zz, 7, j as u32, leaf, i[j], &parts[j].1)
        })
        .collect();
    let m = node(SEED, &addr(0, 0, zz, 8, 0, 0, 0), &roots);

    // Layer 0: arbitrary (unchecked) tree; its root is the layer-1 message.
    let tt = t as u64;
    let sk0: [u128; 64] = std::array::from_fn(|j| secret(5, tt, q0 as u64, j as u32));
    let leaf0 = pk_leaf(SEED, &sk0, 0, 0, tt, 10, 11, q0);
    let path0: [u128; 12] = std::array::from_fn(|r| secret(6, tt, q0 as u64, r as u32));
    let (c0, d0) = grind(|c| {
        trunc(&cat(&[&addr(0, 0, tt, 13, q0, 0, 0), &SEED.to_be_bytes(), &m.to_be_bytes(), &c.to_be_bytes()]))
    });
    let s0 = partial(SEED, &sk0, &digits(d0), 0, 0, tt, 10, q0);
    let m0 = walk(SEED, 0, tt, 12, 0, leaf0, q0, &path0);

    // Layer 1: real upper tree, key index T, tree address 0.
    let (c1, d1) = grind(|c| {
        trunc(&cat(&[&addr(1, 0, 0, 13, t, 0, 0), &SEED.to_be_bytes(), &m0.to_be_bytes(), &c.to_be_bytes()]))
    });
    let s1 = partial(SEED, &sk_up(t), &digits(d1), 1, 0, 0, 10, t);
    let path1: [u128; 12] = std::array::from_fn(|r| lv[r][((t >> r) ^ 1) as usize]);
    assert_eq!(walk(SEED, 1, 0, 12, 0, lv[0][t as usize], t, &path1), r1, "upper path sanity");

    Sl {
        e,
        r,
        i5,
        parts,
        layers: [
            Lay { c: c0, s: s0, path: path0 },
            Lay { c: c1, s: s1, path: path1 },
        ],
    }
}

fn sl_lit(digest: &[u8; 32], seed: u128, u: u128, sg: &Sl) -> String {
    let part = |p: &(u128, [u128; 22])| format!("(0x{:032x}, [{}])", p.0, u128s(&p.1));
    let p4 = format!("[{}, {}, {}, {}]", part(&sg.parts[0]), part(&sg.parts[1]), part(&sg.parts[2]), part(&sg.parts[3]));
    let p5 = format!("[{}]", part(&sg.parts[4]));
    let lay = |l: &Lay| format!("((0x{:064x}, {}, [{}]), [{}])", 0u8, l.c, u128s(&l.s), u128s(&l.path));
    format!(
        "(0x{}, (0x{:032x}, 0x{:032x}), Right(((0x{}, ({}, {})), [{}, {}])), 0x{:032x})",
        hexs(digest),
        seed,
        sg.e,
        hexs(&sg.r),
        p4,
        p5,
        lay(&sg.layers[0]),
        lay(&sg.layers[1]),
        u
    )
}

// ---- tests ----

fn accept_sf(q: u32, path_len: usize) {
    let d = [0x42u8; 32];
    let path: Vec<u128> = (0..path_len).map(|k| secret(7, q as u64, k as u64, 0)).collect();
    let sg = sign_sf(&d, q, path);
    let lit = sf_lit(&d, SEED, sg.e, U, &sg);
    Spend::new(SOURCE).witness("PROOF", lit.as_str()).accepts();
}

fn reject_sf(lit: &str) {
    Spend::new(SOURCE).witness("PROOF", lit).rejects();
}

#[test]
fn stateful_accepts_empty_path_q0() {
    accept_sf(0, 0);
}

#[test]
fn stateful_accepts_path_q5() {
    accept_sf(5, 3);
}

#[test]
fn stateful_accepts_q207_boundary() {
    accept_sf(207, 4);
}

#[test]
fn stateful_accepts_q_above_207() {
    accept_sf(300, 2);
}

#[test]
fn stateful_rejects_other_digest() {
    let d = [0x42u8; 32];
    let path: Vec<u128> = (0..3).map(|k| secret(7, 5, k, 0)).collect();
    let sg = sign_sf(&d, 5, path);
    reject_sf(&sf_lit(&[0x43u8; 32], SEED, sg.e, U, &sg));
}

#[test]
fn stateful_rejects_tampered_counter() {
    let d = [0x42u8; 32];
    let path: Vec<u128> = (0..3).map(|k| secret(7, 5, k, 0)).collect();
    let mut sg = sign_sf(&d, 5, path);
    sg.c = sg.c.wrapping_add(1);
    reject_sf(&sf_lit(&d, SEED, sg.e, U, &sg));
}

#[test]
fn stateful_rejects_tampered_chain_value() {
    let d = [0x42u8; 32];
    let path: Vec<u128> = (0..3).map(|k| secret(7, 5, k, 0)).collect();
    let mut sg = sign_sf(&d, 5, path);
    sg.s[3] ^= 1;
    reject_sf(&sf_lit(&d, SEED, sg.e, U, &sg));
}

#[test]
fn stateful_rejects_tampered_path() {
    let d = [0x42u8; 32];
    let path: Vec<u128> = (0..3).map(|k| secret(7, 5, k, 0)).collect();
    let mut sg = sign_sf(&d, 5, path);
    sg.path[1] ^= 1;
    reject_sf(&sf_lit(&d, SEED, sg.e, U, &sg));
}

#[test]
fn stateful_rejects_wrong_unselected_root() {
    let d = [0x42u8; 32];
    let sg = sign_sf(&d, 0, vec![]);
    reject_sf(&sf_lit(&d, SEED, sg.e, U + 1, &sg));
}

#[test]
fn stateful_rejects_wrong_seed() {
    let d = [0x42u8; 32];
    let sg = sign_sf(&d, 0, vec![]);
    reject_sf(&sf_lit(&d, SEED + 1, sg.e, U, &sg));
}

#[test]
fn stateful_rejects_wrong_expected_root() {
    let d = [0x42u8; 32];
    let sg = sign_sf(&d, 0, vec![]);
    reject_sf(&sf_lit(&d, SEED, sg.e + 1, U, &sg));
}

#[test]
fn stateful_rejects_wrong_key_index() {
    let d = [0x42u8; 32];
    let path: Vec<u128> = (0..3).map(|k| secret(7, 5, k, 0)).collect();
    let mut sg = sign_sf(&d, 5, path);
    sg.q = 6;
    reject_sf(&sf_lit(&d, SEED, sg.e, U, &sg));
}

fn sl_sig() -> Sl {
    sign_sl(&[0x42u8; 32], None)
}

#[test]
fn stateless_accepts() {
    let d = [0x42u8; 32];
    let sg = sl_sig();
    let lit = sl_lit(&d, SEED, U, &sg);
    Spend::new(SOURCE).witness("PROOF", lit.as_str()).accepts();
}

#[test]
fn stateless_rejects_other_digest() {
    let sg = sl_sig();
    reject_sf(&sl_lit(&[0x43u8; 32], SEED, U, &sg));
}

#[test]
fn stateless_rejects_tampered_layer_path() {
    let d = [0x42u8; 32];
    let mut sg = sl_sig();
    sg.layers[1].path[0] ^= 1;
    reject_sf(&sl_lit(&d, SEED, U, &sg));
}

#[test]
fn stateless_rejects_tampered_forest_secret() {
    let d = [0x42u8; 32];
    let mut sg = sl_sig();
    sg.parts[0].0 ^= 1;
    reject_sf(&sl_lit(&d, SEED, U, &sg));
}

#[test]
fn stateless_rejects_wrong_unselected_root() {
    let d = [0x42u8; 32];
    let sg = sl_sig();
    reject_sf(&sl_lit(&d, SEED, U + 1, &sg));
}

#[test]
fn stateless_rejects_sixth_index_nonzero() {
    let d = [0x42u8; 32];
    let sg = sign_sl(&d, Some([7u8; 32]));
    assert_ne!(sg.i5, 0, "fixture must have nonzero fifth-part-sixth index");
    reject_sf(&sl_lit(&d, SEED, U, &sg));
}
