mod common;
use common::{Input, Output, Spend, Tx, sha256};

use simplex::simplicityhl::elements::{SurjectionProof, Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");

const BASE: [u8; 32] = [0xB1; 32];
const QUOTE: [u8; 32] = [0xC2; 32];
const OTHER: [u8; 32] = [0xEE; 32];
const MAKER_SCRIPT: &[u8] = &[0x53];
const OWN_SCRIPT: &[u8] = &[0x51];
const OTHER_SCRIPT: &[u8] = &[0x52];

fn hex32(b: [u8; 32]) -> String {
    format!("0x{}", hex::encode(b))
}

// ---------- deterministic PRNG ----------
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545F4914F6CDD1D)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn pick<T: Copy>(&mut self, xs: &[T]) -> T {
        xs[self.below(xs.len() as u64) as usize]
    }
}

// ---------- case model ----------
#[derive(Clone)]
struct Case {
    executing: usize, // 0 or 1
    in_asset: [u8; 32],
    in_script: Vec<u8>,
    avail: u64,
    price: u64,
    take: u64,
    change: bool,
    outs: Vec<(([u8; 32], u64), Vec<u8>)>,
}

/// Independent statement of the specification (the oracle).
fn spec_accepts(c: &Case) -> bool {
    if c.executing != 0 || c.in_asset != BASE {
        return false;
    }
    let Some(cost) = c.take.checked_mul(c.price) else { return false };
    let out_ok = |i: usize, asset: [u8; 32], amount: u64, script: &[u8]| {
        c.outs
            .get(i)
            .map_or(false, |((a, v), s)| *a == asset && *v == amount && sha256(s) == sha256(script))
    };
    if !out_ok(0, QUOTE, cost, MAKER_SCRIPT) {
        return false;
    }
    if c.change {
        match c.avail.checked_sub(c.take) {
            None => false,
            Some(left) => out_ok(1, BASE, left, &c.in_script),
        }
    } else {
        c.take == c.avail
    }
}

fn run_case(c: &Case) -> bool {
    let mut inputs = vec![Input {
        asset: c.in_asset,
        amount: c.avail,
        script: c.in_script.clone(),
        ..Default::default()
    }];
    if c.executing == 1 {
        inputs.push(Input { asset: BASE, amount: c.avail, script: c.in_script.clone(), txid: [7; 32], ..Default::default() });
    }
    let outputs = c
        .outs
        .iter()
        .map(|((asset, amount), script)| Output { asset: *asset, amount: *amount, script: script.clone() })
        .collect();
    let tx = Tx { inputs, outputs, index: c.executing, ..Default::default() };
    let r = Spend::new(SOURCE)
        .param("BASE", &hex32(BASE))
        .param("QUOTE", &hex32(QUOTE))
        .param("MAKER", &hex32(sha256(MAKER_SCRIPT)))
        .param("PRICE", &c.price.to_string())
        .witness("TAKE", &format!("({}, {})", c.take, c.change))
        .tx(tx)
        .run();
    match r {
        Ok(()) => true,
        Err(f) => {
            assert!(
                f.stage == "execution" || f.stage == "satisfaction",
                "test bug, failure not from the program: {} {}",
                f.stage,
                f.message
            );
            false
        }
    }
}

fn check(c: &Case, label: &str) {
    let want = spec_accepts(c);
    let got = run_case(c);
    assert_eq!(
        got, want,
        "[{label}] contract {} but spec {} : take={} change={} avail={} price={} exec={} outs={:?}",
        if got { "ACCEPTS" } else { "REJECTS" },
        if want { "accepts" } else { "rejects" },
        c.take, c.change, c.avail, c.price, c.executing, c.outs
    );
}

fn base_case(take: u64, change: bool, avail: u64, price: u64) -> Case {
    let mut outs = vec![((QUOTE, take.wrapping_mul(price)), MAKER_SCRIPT.to_vec())];
    if change {
        outs.push(((BASE, avail.wrapping_sub(take)), OWN_SCRIPT.to_vec()));
    }
    Case { executing: 0, in_asset: BASE, in_script: OWN_SCRIPT.to_vec(), avail, price, take, change, outs }
}

// ---------- named boundary tests ----------
#[test]
fn full_take_without_change_accepts() {
    let c = base_case(100, false, 100, 7);
    assert!(spec_accepts(&c));
    check(&c, "full");
}

#[test]
fn partial_take_with_change_accepts() {
    let c = base_case(40, true, 100, 7);
    assert!(spec_accepts(&c));
    check(&c, "partial");
}

#[test]
fn take_everything_with_change_flag_accepts() {
    // change = true, take == avail -> change output of zero BASE is required.
    let c = base_case(100, true, 100, 7);
    assert!(spec_accepts(&c));
    check(&c, "all-with-change");
}

#[test]
fn zero_take_with_change_accepts() {
    let c = base_case(0, true, 100, 7);
    assert!(spec_accepts(&c));
    check(&c, "zero-take");
}

#[test]
fn zero_price_accepts() {
    check(&base_case(5, true, 9, 0), "price0");
    check(&base_case(9, false, 9, 0), "price0-full");
}

#[test]
fn partial_take_without_change_rejects() {
    let c = base_case(40, false, 100, 7);
    assert!(!spec_accepts(&c));
    check(&c, "partial-nochange");
}

#[test]
fn overflow_boundary() {
    let price = 1u64 << 32;
    // exact fit: (2^32 - 1) * 2^32 < 2^64
    let c = base_case(u64::MAX >> 32, true, u64::MAX, price);
    assert!(spec_accepts(&c));
    check(&c, "fits");
    // 2^32 * 2^32 = 2^64 overflows; wrapped cost is 0 and must still reject
    let c = base_case(1 << 32, true, u64::MAX, price);
    assert!(!spec_accepts(&c));
    check(&c, "overflow-wraps-to-zero");
    let c = base_case(u64::MAX, false, u64::MAX, 2);
    assert!(!spec_accepts(&c));
    check(&c, "max*2");
    check(&base_case(u64::MAX, false, u64::MAX, 1), "max*1");
}

#[test]
fn underflow_rejects() {
    let c = base_case(101, true, 100, 1);
    assert!(!spec_accepts(&c));
    check(&c, "underflow");
    let mut c = base_case(1, true, 0, 1);
    c.outs[1].0.1 = u64::MAX; // wrapped difference
    assert!(!spec_accepts(&c));
    check(&c, "underflow-wrapped");
}

#[test]
fn must_be_executing_input_0() {
    let mut c = base_case(100, false, 100, 3);
    c.executing = 1;
    assert!(!spec_accepts(&c));
    check(&c, "index1");
}

#[test]
fn extra_outputs_are_allowed() {
    let mut c = base_case(30, true, 100, 3);
    c.outs.push(((OTHER, 5), OTHER_SCRIPT.to_vec()));
    c.outs.push(((OTHER, 5), vec![]));
    assert!(spec_accepts(&c));
    check(&c, "extra-outs");
    let mut c = base_case(100, false, 100, 3);
    c.outs.push(((OTHER, 12345), OTHER_SCRIPT.to_vec())); // output 1 unconstrained without change
    assert!(spec_accepts(&c));
    check(&c, "unconstrained-out1");
}

#[test]
fn missing_outputs_reject() {
    let mut c = base_case(30, true, 100, 3);
    c.outs.truncate(1);
    check(&c, "no-change-output");
    c.outs.clear();
    check(&c, "no-outputs");
}

// ---------- confidential outputs ----------
const X: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
fn point(prefix: &str) -> Vec<u8> {
    hex::decode(format!("{prefix}{X}")).unwrap()
}
fn conf_asset(tx: &mut Transaction, i: usize) {
    tx.output[i].asset = confidential::Asset::from_commitment(&point("0a")).unwrap();
    let proof = [vec![1, 0, 1], vec![0x11; 64]].concat();
    tx.output[i].witness.surjection_proof = SurjectionProof::from_slice(&proof).unwrap();
}
fn conf_value(tx: &mut Transaction, i: usize) {
    tx.output[i].value = confidential::Value::from_commitment(&point("08")).unwrap();
}
fn conf_out0_asset(tx: &mut Transaction, _: &mut Vec<ElementsUtxo>) { conf_asset(tx, 0) }
fn conf_out0_value(tx: &mut Transaction, _: &mut Vec<ElementsUtxo>) { conf_value(tx, 0) }
fn conf_out1_asset(tx: &mut Transaction, _: &mut Vec<ElementsUtxo>) { conf_asset(tx, 1) }
fn conf_out1_value(tx: &mut Transaction, _: &mut Vec<ElementsUtxo>) { conf_value(tx, 1) }

fn tx_for(c: &Case, edit: Option<fn(&mut Transaction, &mut Vec<ElementsUtxo>)>) -> Tx {
    Tx {
        inputs: vec![Input { asset: BASE, amount: c.avail, script: c.in_script.clone(), ..Default::default() }],
        outputs: c
            .outs
            .iter()
            .map(|((asset, amount), script)| Output { asset: *asset, amount: *amount, script: script.clone() })
            .collect(),
        edit,
        ..Default::default()
    }
}

fn spend_for(c: &Case) -> Spend<'static> {
    Spend::new(SOURCE)
        .param("BASE", &hex32(BASE))
        .param("QUOTE", &hex32(QUOTE))
        .param("MAKER", &hex32(sha256(MAKER_SCRIPT)))
        .param("PRICE", &c.price.to_string())
        .witness("TAKE", &format!("({}, {})", c.take, c.change))
}

#[test]
fn confidential_outputs_reject() {
    let c = base_case(30, true, 100, 3);
    spend_for(&c).tx(tx_for(&c, None)).accepts();
    spend_for(&c).tx(tx_for(&c, Some(conf_out0_asset))).rejects();
    spend_for(&c).tx(tx_for(&c, Some(conf_out0_value))).rejects();
    spend_for(&c).tx(tx_for(&c, Some(conf_out1_asset))).rejects();
    spend_for(&c).tx(tx_for(&c, Some(conf_out1_value))).rejects();
    // without change, output 1 is unconstrained, so confidentiality there is irrelevant
    let mut n = base_case(100, false, 100, 3);
    n.outs.push(((OTHER, 1), OTHER_SCRIPT.to_vec()));
    spend_for(&n).tx(tx_for(&n, Some(conf_out1_value))).accepts();
    spend_for(&n).tx(tx_for(&n, Some(conf_out0_value))).rejects();
}

// ---------- random differential fuzzing ----------
fn random_case(rng: &mut Rng) -> Case {
    let (r1, r2, r3, r4, r5, r6) = (rng.next(), rng.below(100), rng.next(), rng.below(1000), rng.next(), rng.next());
    let price = rng.pick(&[0, 1, 2, 3, 7, 1000, 1 << 32, (1 << 32) + 1, u64::MAX / 2, u64::MAX, r1, r2]);
    let avail = rng.pick(&[0, 1, 2, 100_000, u64::MAX, u64::MAX - 1, r3, r4]);
    let fit = if price == 0 { u64::MAX } else { u64::MAX / price };
    let below_avail = r5 % avail.saturating_add(1).max(1);
    let small = r6 % 50;
    let take = rng.pick(&[
        avail,
        avail.saturating_sub(1),
        avail.saturating_add(1),
        0,
        1,
        below_avail,
        small,
        fit,
        fit.saturating_add(1),
        r1 ^ r3,
    ]);
    let change = rng.below(2) == 0;
    let mut c = base_case(take, change, avail, price);
    if !change && rng.below(2) == 0 {
        c.outs.push(((OTHER, rng.next()), OTHER_SCRIPT.to_vec()));
    }
    if rng.below(2) == 0 {
        c.outs.push(((OTHER, rng.next()), vec![]));
    }
    // mutations (0..=2)
    let n = if rng.below(10) < 4 { 0 } else { 1 + rng.below(2) };
    for _ in 0..n {
        mutate(&mut c, rng);
    }
    c
}

fn bump(rng: &mut Rng, v: u64) -> u64 {
    match rng.below(4) {
        0 => v.wrapping_add(1),
        1 => v.wrapping_sub(1),
        2 => rng.next(),
        _ => 0,
    }
}

fn mutate(c: &mut Case, rng: &mut Rng) {
    match rng.below(16) {
        0 => if let Some(o) = c.outs.get_mut(0) { o.0.0 = rng.pick(&[BASE, OTHER]) },
        1 => if let Some(o) = c.outs.get_mut(0) { o.0.1 = bump(rng, o.0.1) },
        2 => if let Some(o) = c.outs.get_mut(0) { o.1 = rng.pick(&[OWN_SCRIPT, OTHER_SCRIPT, &[][..]]).to_vec() },
        3 => if let Some(o) = c.outs.get_mut(1) { o.0.0 = rng.pick(&[QUOTE, OTHER]) },
        4 => if let Some(o) = c.outs.get_mut(1) { o.0.1 = bump(rng, o.0.1) },
        5 => if let Some(o) = c.outs.get_mut(1) { o.1 = rng.pick(&[MAKER_SCRIPT, OTHER_SCRIPT, &[][..]]).to_vec() },
        6 => if c.outs.len() > 1 { c.outs.remove(1); },
        7 => c.outs.clear(),
        8 => c.in_asset = rng.pick(&[QUOTE, OTHER]),
        9 => c.executing = 1,
        10 => if c.outs.len() > 1 { c.outs.swap(0, 1) },
        11 => c.change = !c.change,
        12 => c.take = bump(rng, c.take),
        13 => if let Some(o) = c.outs.get_mut(1) { o.0.1 = c.avail },
        14 => if let Some(o) = c.outs.get_mut(1) { o.1 = MAKER_SCRIPT.to_vec() },
        _ => c.avail = bump(rng, c.avail),
    }
}

#[test]
fn fuzz_spec_differential() {
    let mut rng = Rng(0x9E3779B97F4A7C15);
    let (mut acc, mut rej) = (0, 0);
    for i in 0..600 {
        let c = random_case(&mut rng);
        if spec_accepts(&c) { acc += 1 } else { rej += 1 }
        check(&c, &format!("fuzz#{i}"));
    }
    println!("fuzz: {acc} accepted, {rej} rejected");
    assert!(acc >= 50 && rej >= 50, "generator is unbalanced");
}

/// Every single-field deviation from a valid spend must be rejected.
#[test]
fn fuzz_single_deviations_reject() {
    let mut rng = Rng(0xD1B54A32D192ED03);
    let mut tested = 0;
    for _ in 0..200 {
        let price = rng.pick(&[1, 2, 5, 1000]);
        let avail = 10 + rng.below(1000);
        let take = rng.below(avail + 1);
        let change = rng.below(2) == 0;
        let (take, change) = if change { (take, true) } else { (avail, false) };
        let valid = base_case(take, change, avail, price);
        assert!(spec_accepts(&valid));
        for k in 0..6 {
            let mut c = valid.clone();
            match k {
                0 => c.outs[0].0.1 = c.outs[0].0.1.wrapping_add(1),
                1 => c.outs[0].0.0 = OTHER,
                2 => c.outs[0].1 = OTHER_SCRIPT.to_vec(),
                3 => c.in_asset = OTHER,
                4 => c.executing = 1,
                _ => if change {
                    c.outs[1].0.1 = c.outs[1].0.1.wrapping_add(1)
                } else {
                    c.take = c.take.wrapping_sub(1)
                },
            }
            assert!(!spec_accepts(&c));
            assert!(!run_case(&c), "contract accepted a spec-rejected spend (deviation {k})");
            tested += 1;
        }
        assert!(run_case(&valid), "contract rejected a spec-accepted spend");
    }
    assert!(tested > 0);
}

// ---------- `simplex test --fuzz` entry points ----------
// The tests above run under `simplex test --no-simplex`; these wrappers run the
// same bodies under `simplex test --fuzz`.
macro_rules! fuzz_entry {
    ($($name:ident),* $(,)?) => {
        mod as_fuzz {
            $(
                #[simplex::fuzz]
                fn $name(_ctx: simplex::TestContext<simplex::FuzzMode>) {
                    super::$name()
                }
            )*
        }
    };
}
fuzz_entry!(
    full_take_without_change_accepts,
    partial_take_with_change_accepts,
    take_everything_with_change_flag_accepts,
    zero_take_with_change_accepts,
    zero_price_accepts,
    partial_take_without_change_rejects,
    overflow_boundary,
    underflow_rejects,
    must_be_executing_input_0,
    extra_outputs_are_allowed,
    missing_outputs_reject,
    confidential_outputs_reject,
    fuzz_spec_differential,
    fuzz_single_deviations_reject,
);
