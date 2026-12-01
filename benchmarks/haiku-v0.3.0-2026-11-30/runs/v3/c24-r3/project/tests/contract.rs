mod common;

use common::{sha256, Spend};
use std::sync::OnceLock;

const SOURCE: &str = include_str!("../simf/contract.simf");
const SEED: u128 = 0x00112233_44556677_8899aabb_ccddeeff;

// ---------- Independent native reference of the predicate (used only to build proofs) ----------

type Seg = Vec<u8>;

fn e4(x: u32) -> Seg {
    x.to_be_bytes().to_vec()
}
fn e8(x: u64) -> Seg {
    x.to_be_bytes().to_vec()
}
fn e16(x: u128) -> Seg {
    x.to_be_bytes().to_vec()
}
fn e32(x: &[u8; 32]) -> Seg {
    x.to_vec()
}
fn tag(name: &[u8]) -> Seg {
    name.to_vec()
}
fn cat(parts: Vec<Seg>) -> Seg {
    parts.concat()
}
fn hh(data: Seg) -> u128 {
    let d = sha256(&data);
    u128::from_be_bytes(d[..16].try_into().unwrap())
}
fn pad(seed: u128) -> Seg {
    cat(vec![e16(seed), vec![0u8; 48]])
}
/// A(L, 0, tl, ty, u, v, w)
fn addr(l: u32, tl: u32, ty: u32, u: u32, v: u32, w: u32) -> Seg {
    cat(vec![e4(l), e4(0), e8(tl as u64), e4(ty), e4(u), e4(v), e4(w)])
}
/// Sum of base-4 digits of a 128-bit value (order-independent).
fn digit_sum(d: u128) -> u32 {
    let hi = 0xAAAA_AAAA_AAAA_AAAA_AAAA_AAAA_AAAA_AAAAu128;
    let lo = 0x5555_5555_5555_5555_5555_5555_5555_5555u128;
    2 * (d & hi).count_ones() + (d & lo).count_ones()
}
fn digits(d: u128) -> [u32; 64] {
    std::array::from_fn(|j| ((d >> (126 - 2 * j)) & 3) as u32)
}
/// Chain steps t in `steps` applied to x, chain address (l, tl, c, q, j, t).
fn apply(seed: u128, l: u32, tl: u32, c: u32, q: u32, j: u32, mut x: u128, steps: std::ops::Range<u32>) -> u128 {
    for t in steps {
        x = hh(cat(vec![pad(seed), addr(l, tl, c, q, j, t), e16(x)]));
    }
    x
}
fn leaf_of(seed: u128, l: u32, tl: u32, p: u32, q: u32, ends: &[u128; 64]) -> u128 {
    let mut m = cat(vec![pad(seed), addr(l, tl, p, q, 0, 0)]);
    for e in ends {
        m.extend(e16(*e));
    }
    hh(m)
}
/// Public endpoints of a one-time key: full chains t = 0..=2 from the secret start values.
fn ends_of(seed: u128, l: u32, tl: u32, c: u32, q: u32, sec: &[u128; 64]) -> [u128; 64] {
    std::array::from_fn(|j| apply(seed, l, tl, c, q, j as u32, sec[j], 0..3))
}
/// Verifier-side one-time reconstruction from digest and revealed values.
fn ot_leaf(seed: u128, d: u128, l: u32, tl: u32, q: u32, c: u32, p: u32, s: &[u128; 64]) -> (u128, u32) {
    let dg = digits(d);
    let ends: [u128; 64] = std::array::from_fn(|j| apply(seed, l, tl, c, q, j as u32, s[j], dg[j]..3));
    let sum: u32 = dg.iter().sum();
    (leaf_of(seed, l, tl, p, q, &ends), sum)
}
/// Sibling walk: parity of index decides side; index halves before each hash.
fn merkle_up(seed: u128, l: u32, tl: u32, ty: u32, u: u32, i0: u32, v0: u128, sibs: &[u128]) -> u128 {
    let mut i = i0;
    let mut v = v0;
    for (k, b) in sibs.iter().enumerate() {
        let r = k as u32 + 1;
        let (left, right) = if i % 2 == 0 { (v, *b) } else { (*b, v) };
        i >>= 1;
        v = hh(cat(vec![pad(seed), addr(l, tl, ty, u, r, i), e16(left), e16(right)]));
    }
    v
}
fn stateful_fold(seed: u128, leaf: u128, q: u32, path: &[u128]) -> u128 {
    let (mut h, mut right) = if q == 207 { (1u32, true) } else { (207u32.wrapping_sub(q), false) };
    let mut v = leaf;
    for b in path {
        let (l, r) = if right { (*b, v) } else { (v, *b) };
        v = hh(cat(vec![pad(seed), addr(0, 0, 2, 0, h, 0), e16(l), e16(r)]));
        h = h.wrapping_add(1);
        right = true;
    }
    v
}
fn final_root(seed: u128, left: u128, right: u128) -> u128 {
    hh(cat(vec![pad(seed), addr(0, 0, 16, 0, 0, 0), e16(left), e16(right)]))
}
fn grind_c(f: impl Fn(u32) -> u128) -> (u32, u128) {
    for c in 0u32.. {
        let d = f(c);
        if digit_sum(d) == 140 {
            return (c, d);
        }
    }
    unreachable!()
}
fn msg(name: &[u8]) -> [u8; 32] {
    sha256(name)
}

// ---------- Proof data and witness literal rendering ----------

#[derive(Clone)]
struct Ots {
    r: [u8; 32],
    c: u32,
    s: [u128; 64],
}
#[derive(Clone)]
struct Stateful {
    ots: Ots,
    path: Vec<u128>,
    q: u32,
}
#[derive(Clone)]
struct FPart {
    s: u128,
    path: [u128; 22],
}
#[derive(Clone)]
struct Forest {
    r: [u8; 32],
    parts: [FPart; 5],
}
#[derive(Clone)]
struct Layer {
    ots: Ots,
    path: [u128; 12],
}
#[derive(Clone)]
struct Stateless {
    forest: Forest,
    layers: [Layer; 2],
}
#[derive(Clone)]
enum Sig {
    Stateful(Stateful),
    Stateless(Stateless),
}
#[derive(Clone)]
struct Proof {
    msg: [u8; 32],
    seed: u128,
    expected: u128,
    unselected: u128,
    sig: Sig,
}

fn lit128(x: u128) -> String {
    format!("0x{x:032x}")
}
fn join(items: impl Iterator<Item = String>) -> String {
    items.collect::<Vec<_>>().join(", ")
}
fn lit_ots(o: &Ots) -> String {
    format!("(0x{}, {}, [{}])", hex::encode(o.r), o.c, join(o.s.iter().map(|x| lit128(*x))))
}
fn lit_fpart(p: &FPart) -> String {
    format!("({}, [{}])", lit128(p.s), join(p.path.iter().map(|x| lit128(*x))))
}
fn lit_layer(l: &Layer) -> String {
    format!("({}, [{}])", lit_ots(&l.ots), join(l.path.iter().map(|x| lit128(*x))))
}

impl Proof {
    fn lit(&self) -> String {
        let sig = match &self.sig {
            Sig::Stateful(s) => format!(
                "Left(({}, list![{}], {}))",
                lit_ots(&s.ots),
                join(s.path.iter().map(|x| lit128(*x))),
                s.q
            ),
            Sig::Stateless(s) => {
                let f = &s.forest;
                let forest = format!(
                    "(0x{}, ([{}, {}, {}, {}], [{}]))",
                    hex::encode(f.r),
                    lit_fpart(&f.parts[0]),
                    lit_fpart(&f.parts[1]),
                    lit_fpart(&f.parts[2]),
                    lit_fpart(&f.parts[3]),
                    lit_fpart(&f.parts[4]),
                );
                format!("Right(({}, [{}, {}]))", forest, lit_layer(&s.layers[0]), lit_layer(&s.layers[1]))
            }
        };
        format!(
            "(0x{}, ({}, {}), {}, {})",
            hex::encode(self.msg),
            lit128(self.seed),
            lit128(self.expected),
            sig,
            lit128(self.unselected)
        )
    }
}

// ---------- Valid proof builders ----------

fn build_stateful(seed: u128, q: u32, m: usize, msg: [u8; 32]) -> Proof {
    let sec: [u128; 64] = std::array::from_fn(|j| hh(cat(vec![tag(b"stateful-sec"), e4(q), e4(j as u32)])));
    let leaf = leaf_of(seed, 0, 0, 1, q, &ends_of(seed, 0, 0, 0, q, &sec));
    let path: Vec<u128> = (0..m).map(|k| hh(cat(vec![tag(b"stateful-sib"), e4(q), e4(k as u32)]))).collect();
    // Selected root is independent of the expected root, so it can be fixed first.
    let x = stateful_fold(seed, leaf, q, &path);
    let unselected = hh(cat(vec![tag(b"stateful-unselected"), e4(q)]));
    let expected = final_root(seed, x, unselected);
    let r: [u8; 32] = sha256(&cat(vec![tag(b"stateful-rand"), e4(q)]));
    let d0 = hh(cat(vec![addr(0, 0, 4, 0, 0, 0), e32(&r), e16(seed), e16(expected), e32(&msg)]));
    let (c, d1) = grind_c(|c| hh(cat(vec![addr(0, 0, 3, q, 0, 0), e16(seed), e16(d0), e4(c)])));
    let dg = digits(d1);
    let s: [u128; 64] = std::array::from_fn(|j| apply(seed, 0, 0, 0, q, j as u32, sec[j], 0..dg[j]));
    let (lf, sum) = ot_leaf(seed, d1, 0, 0, q, 0, 1, &s);
    assert_eq!(lf, leaf, "stateful reconstruction must hit the fixed leaf");
    assert_eq!(sum, 140);
    Proof {
        msg,
        seed,
        expected,
        unselected,
        sig: Sig::Stateful(Stateful { ots: Ots { r, c, s }, path, q }),
    }
}

fn sec_l1(q: u32) -> [u128; 64] {
    std::array::from_fn(|j| hh(cat(vec![tag(b"layer1-sec"), e4(q), e4(j as u32)])))
}

/// Full layer-1 tree (4096 one-time leaves, height 12). levels[12][0] is its root.
fn layer1_levels(seed: u128) -> Vec<Vec<u128>> {
    let leaves: Vec<u128> = (0..4096u32)
        .map(|q| leaf_of(seed, 1, 0, 11, q, &ends_of(seed, 1, 0, 10, q, &sec_l1(q))))
        .collect();
    let mut levels = vec![leaves];
    for r in 1..=12u32 {
        let next: Vec<u128> = {
            let prev = levels.last().unwrap();
            (0..prev.len() / 2)
                .map(|k| hh(cat(vec![pad(seed), addr(1, 0, 12, 0, r, k as u32), e16(prev[2 * k]), e16(prev[2 * k + 1])])))
                .collect()
        };
        levels.push(next);
    }
    levels
}

/// (idx[0..6], z) from the forest digest F, using 22-bit windows and B = bits 96..127.
fn fidx(f: &[u8; 32]) -> ([u32; 6], u32) {
    let bit = |k: u32| -> u32 { ((f[31 - (k / 8) as usize] >> (k % 8)) & 1) as u32 };
    let field = |shift: u32, width: u32| -> u32 { (0..width).fold(0u32, |acc, b| acc | (bit(shift + b) << b)) };
    let idx: [u32; 6] = std::array::from_fn(|j| field(234 - 22 * (j as u32), 22));
    let bcol = field(96, 32);
    let z = (bcol << 4) >> 8;
    (idx, z)
}

fn build_stateless(seed: u128, msg: [u8; 32]) -> Proof {
    let levels = layer1_levels(seed);
    let x = levels[12][0];
    let unselected = hh(cat(vec![tag(b"stateless-unselected")]));
    // Stateless: left = unselected, right = selected. The selected root x is fixed by the tree.
    let expected = final_root(seed, unselected, x);

    // Grind forest randomness so that i_5 = 0.
    let mut rnd = [0u8; 32];
    let mut n: u64 = 0;
    let (idx, z) = loop {
        rnd[24..].copy_from_slice(&n.to_be_bytes());
        let f = sha256(&cat(vec![addr(0, 0, 14, 0, 0, 0), e32(&rnd), e16(seed), e16(expected), e32(&msg)]));
        let (idx, z) = fidx(&f);
        if idx[5] == 0 {
            break (idx, z);
        }
        n += 1;
    };
    let q = z & 0xfff;
    let t = z >> 12;

    let parts: [FPart; 5] = std::array::from_fn(|j| FPart {
        s: hh(cat(vec![tag(b"forest-sec"), e4(j as u32)])),
        path: std::array::from_fn(|r| hh(cat(vec![tag(b"forest-sib"), e4(j as u32), e4(r as u32)]))),
    });
    let roots: Vec<u128> = (0..5)
        .map(|j| {
            let p = &parts[j];
            let v0 = hh(cat(vec![pad(seed), addr(0, z, 6, j as u32, 0, idx[j]), e16(p.s)]));
            merkle_up(seed, 0, z, 7, j as u32, idx[j], v0, &p.path)
        })
        .collect();
    let mut m_in = vec![pad(seed), addr(0, z, 8, 0, 0, 0)];
    for v in &roots {
        m_in.push(e16(*v));
    }
    let m = hh(cat(m_in));

    // Layer 0: arbitrary chain values and path; only its output feeds layer 1.
    let s0: [u128; 64] = std::array::from_fn(|j| hh(cat(vec![tag(b"layer0-chain"), e4(j as u32)])));
    let path0: [u128; 12] = std::array::from_fn(|r| hh(cat(vec![tag(b"layer0-sib"), e4(r as u32)])));
    let (c0, d0) = grind_c(|c| hh(cat(vec![addr(0, t, 13, q, 0, 0), e16(seed), e16(m), e4(c)])));
    let (leaf0, sum0) = ot_leaf(seed, d0, 0, t, q, 10, 11, &s0);
    assert_eq!(sum0, 140);
    let m0 = merkle_up(seed, 0, t, 12, 0, q, leaf0, &path0);

    // Layer 1: key index t, tree address 0 (real tree). Digest uses layer-0 output.
    let t1 = (t >> 12) & 0xfff;
    let (c1, d1) = grind_c(|c| hh(cat(vec![addr(1, t1, 13, t, 0, 0), e16(seed), e16(m0), e4(c)])));
    let dg = digits(d1);
    let sec_t = sec_l1(t);
    let s1: [u128; 64] = std::array::from_fn(|j| apply(seed, 1, t1, 10, t, j as u32, sec_t[j], 0..dg[j]));
    let (leaf1, sum1) = ot_leaf(seed, d1, 1, t1, t, 10, 11, &s1);
    assert_eq!(sum1, 140);
    assert_eq!(leaf1, levels[0][t as usize], "layer-1 reconstruction must hit the tree leaf");
    let path1: [u128; 12] = std::array::from_fn(|r| levels[r][((t as usize) >> r) ^ 1]);
    let m1 = merkle_up(seed, 1, t1, 12, 0, t, leaf1, &path1);
    assert_eq!(m1, x, "layer-1 path must reach the real tree root");

    Proof {
        msg,
        seed,
        expected,
        unselected,
        sig: Sig::Stateless(Stateless {
            forest: Forest { r: rnd, parts },
            layers: [
                Layer { ots: Ots { r: [0x11; 32], c: c0, s: s0 }, path: path0 },
                Layer { ots: Ots { r: [0x22; 32], c: c1, s: s1 }, path: path1 },
            ],
        }),
    }
}

// ---------- Cached valid proofs (grinding is expensive, so build each once) ----------

fn stateful_q5() -> &'static Proof {
    static P: OnceLock<Proof> = OnceLock::new();
    P.get_or_init(|| build_stateful(SEED, 5, 3, msg(b"digest-a")))
}
fn stateful_q207() -> &'static Proof {
    static P: OnceLock<Proof> = OnceLock::new();
    P.get_or_init(|| build_stateful(SEED, 207, 2, msg(b"digest-a")))
}
fn stateful_q300() -> &'static Proof {
    static P: OnceLock<Proof> = OnceLock::new();
    P.get_or_init(|| build_stateful(SEED, 300, 2, msg(b"digest-a")))
}
fn stateful_q0_empty() -> &'static Proof {
    static P: OnceLock<Proof> = OnceLock::new();
    P.get_or_init(|| build_stateful(SEED, 0, 0, msg(b"digest-a")))
}
fn stateless() -> &'static Proof {
    static P: OnceLock<Proof> = OnceLock::new();
    P.get_or_init(|| build_stateless(SEED, msg(b"digest-a")))
}

fn accept(p: &Proof) {
    Spend::new(SOURCE).witness("PROOF", &p.lit()).accepts();
}
fn reject(p: &Proof) {
    Spend::new(SOURCE).witness("PROOF", &p.lit()).rejects();
}
fn stateful_mut(p: &mut Proof) -> &mut Stateful {
    match &mut p.sig {
        Sig::Stateful(s) => s,
        Sig::Stateless(_) => panic!("expected stateful"),
    }
}
fn stateless_mut(p: &mut Proof) -> &mut Stateless {
    match &mut p.sig {
        Sig::Stateless(s) => s,
        Sig::Stateful(_) => panic!("expected stateless"),
    }
}

// ---------- Acceptance ----------

#[test]
fn accepts_stateful_q5_with_three_siblings() {
    accept(stateful_q5());
}

#[test]
fn accepts_stateful_q207_special_case() {
    accept(stateful_q207());
}

#[test]
fn accepts_stateful_q300_index_above_207() {
    accept(stateful_q300());
}

#[test]
fn accepts_stateful_empty_path_root_is_leaf() {
    accept(stateful_q0_empty());
}

#[test]
fn accepts_stateless_valid_proof() {
    accept(stateless());
}

#[test]
fn accepts_stateless_when_layer_randomness_changes() {
    // Layer one-time randomness is ignored by the predicate.
    let mut p = stateless().clone();
    stateless_mut(&mut p).layers[0].ots.r = [0xee; 32];
    stateless_mut(&mut p).layers[1].ots.r = [0x01; 32];
    accept(&p);
}

// ---------- Rejection: stateful ----------

#[test]
fn rejects_stateful_wrong_message_digest() {
    let mut p = stateful_q5().clone();
    p.msg[0] ^= 1;
    reject(&p);
}

#[test]
fn rejects_stateful_wrong_expected_root() {
    let mut p = stateful_q5().clone();
    p.expected ^= 1;
    reject(&p);
}

#[test]
fn rejects_stateful_wrong_seed() {
    let mut p = stateful_q5().clone();
    p.seed ^= 1;
    reject(&p);
}

#[test]
fn rejects_stateful_wrong_unselected_root() {
    let mut p = stateful_q5().clone();
    p.unselected ^= 1;
    reject(&p);
}

#[test]
fn rejects_stateful_tampered_chain_value() {
    let mut p = stateful_q5().clone();
    stateful_mut(&mut p).ots.s[7] ^= 1;
    reject(&p);
}

#[test]
fn rejects_stateful_tampered_path_element() {
    let mut p = stateful_q5().clone();
    stateful_mut(&mut p).path[1] ^= 1;
    reject(&p);
}

#[test]
fn rejects_stateful_truncated_path() {
    let mut p = stateful_q5().clone();
    stateful_mut(&mut p).path.pop();
    reject(&p);
}

#[test]
fn rejects_stateful_extra_path_element() {
    let mut p = stateful_q5().clone();
    stateful_mut(&mut p).path.push(12345);
    reject(&p);
}

#[test]
fn rejects_stateful_changed_key_index() {
    let mut p = stateful_q5().clone();
    stateful_mut(&mut p).q += 1;
    reject(&p);
}

#[test]
fn rejects_stateful_changed_counter() {
    let mut p = stateful_q5().clone();
    stateful_mut(&mut p).ots.c += 1;
    reject(&p);
}

#[test]
fn rejects_stateful_changed_randomness() {
    let mut p = stateful_q5().clone();
    stateful_mut(&mut p).ots.r[0] ^= 1;
    reject(&p);
}

#[test]
fn rejects_stateful_q207_tampered_path() {
    let mut p = stateful_q207().clone();
    stateful_mut(&mut p).path[0] ^= 1;
    reject(&p);
}

// ---------- Rejection: stateless ----------

#[test]
fn rejects_stateless_wrong_message_digest() {
    let mut p = stateless().clone();
    p.msg[31] ^= 1;
    reject(&p);
}

#[test]
fn rejects_stateless_wrong_forest_randomness() {
    let mut p = stateless().clone();
    stateless_mut(&mut p).forest.r[31] ^= 1;
    reject(&p);
}

#[test]
fn rejects_stateless_tampered_forest_secret() {
    let mut p = stateless().clone();
    stateless_mut(&mut p).forest.parts[2].s ^= 1;
    reject(&p);
}

#[test]
fn rejects_stateless_tampered_forest_path() {
    let mut p = stateless().clone();
    stateless_mut(&mut p).forest.parts[4].path[10] ^= 1;
    reject(&p);
}

#[test]
fn rejects_stateless_tampered_layer0_path() {
    let mut p = stateless().clone();
    stateless_mut(&mut p).layers[0].path[3] ^= 1;
    reject(&p);
}

#[test]
fn rejects_stateless_tampered_layer1_chain_value() {
    let mut p = stateless().clone();
    stateless_mut(&mut p).layers[1].ots.s[0] ^= 1;
    reject(&p);
}

#[test]
fn rejects_stateless_tampered_layer1_path() {
    let mut p = stateless().clone();
    stateless_mut(&mut p).layers[1].path[11] ^= 1;
    reject(&p);
}

#[test]
fn rejects_stateless_changed_layer1_counter() {
    let mut p = stateless().clone();
    stateless_mut(&mut p).layers[1].ots.c += 1;
    reject(&p);
}

#[test]
fn rejects_stateless_wrong_expected_root() {
    let mut p = stateless().clone();
    p.expected ^= 1;
    reject(&p);
}

#[test]
fn rejects_stateless_wrong_unselected_root() {
    let mut p = stateless().clone();
    p.unselected ^= 1;
    reject(&p);
}
