//! Model-based fuzz tests for the fixed-price swap.
//! `model` is a direct transcription of the specification, evaluated on the spend the
//! contract actually sees. Random spends (valid and mutated) must be accepted/rejected
//! exactly as the model says.
mod common;
use common::{Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::elements::{SurjectionProof, Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");
const BASE: [u8; 32] = [1; 32];
const QUOTE: [u8; 32] = [2; 32];
const MAKER_SCRIPT: [u8; 1] = [0x52];
const IN_SCRIPT: [u8; 1] = [0x51];
const OTHER_SCRIPT: [u8; 1] = [0x53];

fn hex32(b: &[u8; 32]) -> String {
    format!("0x{}", hex::encode(b))
}

#[derive(Clone, Debug)]
struct Case {
    price: u64,
    take: u64,
    change: bool,
    tx: Tx,
}

/// The specification, nothing else.
fn model(c: &Case) -> bool {
    let tx = &c.tx;
    if tx.index != 0 {
        return false;
    }
    let i0 = &tx.inputs[0];
    if i0.asset != BASE {
        return false;
    }
    let Some(cost) = c.take.checked_mul(c.price) else { return false };
    let Some(o0) = tx.outputs.first() else { return false };
    if o0.asset != QUOTE || o0.amount != cost || sha256(&o0.script) != sha256(&MAKER_SCRIPT) {
        return false;
    }
    if c.change {
        let Some(left) = i0.amount.checked_sub(c.take) else { return false };
        let Some(o1) = tx.outputs.get(1) else { return false };
        o1.asset == BASE && o1.amount == left && sha256(&o1.script) == sha256(&i0.script)
    } else {
        c.take == i0.amount
    }
}

fn spend(c: &Case) -> Spend<'static> {
    Spend::new(SOURCE)
        .param("BASE", &hex32(&BASE))
        .param("QUOTE", &hex32(&QUOTE))
        .param("PRICE", &c.price.to_string())
        .param("MAKER", &hex32(&sha256(&MAKER_SCRIPT)))
        .witness("TAKE", &format!("({}, {})", c.take, c.change))
        .tx(c.tx.clone())
}

/// Executes the contract; true = accepted. Any non-execution failure is a test bug.
fn contract_accepts(c: &Case) -> bool {
    match spend(c).run() {
        Ok(()) => true,
        Err(e) => {
            assert_eq!(e.stage, "execution", "not a program rejection ({}): {c:?}", e.message);
            false
        }
    }
}

#[track_caller]
fn check(c: &Case) {
    let expected = model(c);
    let actual = contract_accepts(c);
    assert_eq!(actual, expected, "contract accepted={actual}, specification says {expected}: {c:#?}");
}

fn build(price: u64, take: u64, change: bool, avail: u64) -> Case {
    let mut outputs = vec![Output {
        asset: QUOTE,
        amount: take.wrapping_mul(price),
        script: MAKER_SCRIPT.to_vec(),
    }];
    if change {
        outputs.push(Output { asset: BASE, amount: avail.wrapping_sub(take), script: IN_SCRIPT.to_vec() });
    }
    outputs.push(Output::fee(1));
    let inputs = vec![Input { asset: BASE, amount: avail, script: IN_SCRIPT.to_vec(), ..Default::default() }];
    Case { price, take, change, tx: Tx { inputs, outputs, ..Default::default() } }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn pick(&mut self, v: &[u64]) -> u64 {
        v[self.below(v.len() as u64) as usize]
    }
}

fn generate(r: &mut Rng) -> Case {
    let price = if r.below(4) == 0 {
        r.below(1 << 20)
    } else {
        r.pick(&[0, 1, 2, 3, 1000, 1 << 32, (1 << 32) + 1, u64::MAX / 2, u64::MAX])
    };
    let mut avail = if r.below(4) == 0 { r.next() } else { r.pick(&[0, 1, 2, 100, 1000, 1 << 32, u64::MAX]) };
    let change = r.below(2) == 0;
    let limit = if price > 0 { u64::MAX / price } else { 5 };
    let take = match r.below(9) {
        0 => avail,
        1 => avail.saturating_sub(1),
        2 => avail.saturating_add(1),
        3 => 0,
        4 => 1,
        5 => r.next(),
        6 => limit,
        7 => limit.saturating_add(1),
        _ => r.below(2000),
    };
    if r.below(3) != 0 {
        avail = avail.max(take);
    }
    if !change && r.below(4) != 0 {
        avail = take;
    }
    build(price, take, change, avail)
}

fn flip(a: &mut [u8; 32], r: &mut Rng) {
    a[r.below(32) as usize] ^= 1 << r.below(8);
}

fn mutate(c: &mut Case, r: &mut Rng) {
    let k = r.below(26);
    let n = c.tx.outputs.len();
    match k {
        0 => c.tx.outputs[0].amount = c.tx.outputs[0].amount.wrapping_add(1),
        1 => c.tx.outputs[0].amount = c.tx.outputs[0].amount.wrapping_sub(1),
        2 => flip(&mut c.tx.outputs[0].asset, r),
        3 => c.tx.outputs[0].script = OTHER_SCRIPT.to_vec(),
        4 if n > 1 => c.tx.outputs[1].amount = c.tx.outputs[1].amount.wrapping_add(1),
        5 if n > 1 => c.tx.outputs[1].amount = c.tx.outputs[1].amount.wrapping_sub(1),
        6 if n > 1 => flip(&mut c.tx.outputs[1].asset, r),
        7 if n > 1 => c.tx.outputs[1].script = OTHER_SCRIPT.to_vec(),
        8 => {
            let second = Input { txid: [9; 32], ..c.tx.inputs[0].clone() };
            c.tx.inputs.push(second);
            c.tx.index = 1;
        }
        9 => flip(&mut c.tx.inputs[0].asset, r),
        10 => c.tx.inputs[0].script = OTHER_SCRIPT.to_vec(),
        11 if n > 1 => c.tx.outputs.swap(0, 1),
        12 if n > 1 => {
            c.tx.outputs.remove(1);
        }
        13 => {
            c.tx.outputs.remove(0);
        }
        14 => c.take = c.take.wrapping_add(1),
        15 => c.take = c.take.wrapping_sub(1),
        16 => c.change = !c.change,
        17 => c.tx.inputs[0].amount = c.tx.inputs[0].amount.wrapping_add(1),
        18 => c.tx.inputs[0].amount = c.tx.inputs[0].amount.wrapping_sub(1),
        19 => c.price = c.price.wrapping_add(1),
        20 => c.tx.outputs[0].asset = BASE,
        21 if n > 1 => c.tx.outputs[1].asset = QUOTE,
        // Unrequested changes must not matter.
        22 => c.tx.inputs.push(Input { txid: [9; 32], asset: [7; 32], amount: 5, ..Default::default() }),
        23 => c.tx.outputs.push(Output { asset: [5; 32], amount: 77, script: vec![0x55] }),
        24 => {
            c.tx.version = 1;
            c.tx.locktime = 500;
        }
        // Hit the exact 64-bit product boundary regardless of the generated take.
        _ => {
            c.take = if c.price > 0 { u64::MAX / c.price } else { c.take };
            c.tx.outputs[0].amount = c.take.wrapping_mul(c.price);
        }
    }
}

fn fuzz(seed: u64, rounds: usize) {
    let mut r = Rng(seed);
    let (mut accepted, mut change_ok, mut full_ok, mut rejected) = (0, 0, 0, 0);
    for _ in 0..rounds {
        let mut c = generate(&mut r);
        for _ in 0..r.below(3) {
            mutate(&mut c, &mut r);
        }
        check(&c);
        if model(&c) {
            accepted += 1;
            if c.change { change_ok += 1 } else { full_ok += 1 }
        } else {
            rejected += 1;
        }
    }
    eprintln!("seed {seed}: accepted {accepted} (change {change_ok}, whole {full_ok}), rejected {rejected}");
    assert!(change_ok >= rounds / 20 && full_ok >= rounds / 20 && rejected >= rounds / 5, "weak coverage");
}

#[test]
fn fuzz_seed_1() {
    fuzz(0x9E37_79B9_7F4A_7C15, 2000);
}
#[test]
fn fuzz_seed_2() {
    fuzz(0xD1B5_4A32_D192_ED03, 2000);
}
#[test]
fn fuzz_seed_3() {
    fuzz(0x1234_5678_9ABC_DEF1, 2000);
}
#[test]
fn fuzz_seed_4() {
    fuzz(0xFEDC_BA98_7654_3211, 2000);
}

// ---- Deterministic cases at the exact boundaries ----

#[test]
fn accepts_with_change() {
    spend(&build(3, 40, true, 100)).accepts();
    spend(&build(3, 100, true, 100)).accepts(); // change of zero
    spend(&build(3, 0, true, 100)).accepts(); // take nothing
    spend(&build(0, 7, true, 100)).accepts(); // free price
}

#[test]
fn accepts_without_change_only_for_whole_amount() {
    spend(&build(3, 100, false, 100)).accepts();
    spend(&build(3, 0, false, 0)).accepts();
    spend(&build(3, 99, false, 100)).rejects();
    spend(&build(3, 101, false, 100)).rejects();
    spend(&build(3, 0, false, 100)).rejects();
}

#[test]
fn product_must_fit_in_64_bits() {
    let p = 1u64 << 32;
    spend(&build(p, p - 1, true, u64::MAX)).accepts();
    // take * price = 2^64 wraps to 0: the wrapped payment must not be accepted.
    spend(&build(p, p, true, u64::MAX)).rejects();
    spend(&build(u64::MAX, 1, true, 5)).accepts();
    spend(&build(u64::MAX, 2, true, 5)).rejects();
    spend(&build(u64::MAX, u64::MAX, false, u64::MAX)).rejects();
    spend(&build(1, u64::MAX, false, u64::MAX)).accepts();
}

#[test]
fn change_cannot_underflow() {
    spend(&build(1, 101, true, 100)).rejects(); // left wraps to 2^64 - 1
    spend(&build(1, 100, true, 100)).accepts();
    spend(&build(1, 0, true, 0)).accepts();
}

#[test]
fn must_be_input_zero() {
    let mut c = build(2, 10, true, 50);
    c.tx.inputs.push(Input { txid: [9; 32], ..c.tx.inputs[0].clone() });
    c.tx.index = 1;
    spend(&c).rejects();
    c.tx.index = 0;
    spend(&c).accepts();
}

#[test]
fn outputs_are_checked_field_by_field() {
    let base = build(2, 10, true, 50);
    spend(&base).accepts();
    let mut c = base.clone();
    c.tx.outputs[0].amount += 1;
    spend(&c).rejects();
    let mut c = base.clone();
    c.tx.outputs[0].asset = BASE;
    spend(&c).rejects();
    let mut c = base.clone();
    c.tx.outputs[0].script = OTHER_SCRIPT.to_vec();
    spend(&c).rejects();
    let mut c = base.clone();
    c.tx.outputs[1].amount += 1;
    spend(&c).rejects();
    let mut c = base.clone();
    c.tx.outputs[1].asset = QUOTE;
    spend(&c).rejects();
    let mut c = base.clone();
    c.tx.outputs[1].script = MAKER_SCRIPT.to_vec();
    spend(&c).rejects();
    let mut c = base.clone();
    c.tx.inputs[0].asset = QUOTE;
    spend(&c).rejects();
    // Unrequested differences are fine.
    let mut c = base.clone();
    c.tx.outputs.push(Output { asset: [8; 32], amount: 3, script: vec![0x77] });
    c.tx.inputs.push(Input { txid: [9; 32], ..Default::default() });
    c.tx.version = 1;
    c.tx.locktime = 1234;
    spend(&c).accepts();
}

// ---- Confidential values are not explicit ----

fn point(prefix: &str) -> Vec<u8> {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    hex::decode(format!("{prefix}{x}")).unwrap()
}
fn conf_output(tx: &mut Transaction, i: usize, asset: bool, value: bool) {
    let o = &mut tx.output[i];
    if asset {
        o.asset = confidential::Asset::from_commitment(&point("0a")).unwrap();
        let proof = [vec![1, 0, 1], vec![0x11; 64]].concat();
        o.witness.surjection_proof = SurjectionProof::from_slice(&proof).unwrap();
    }
    if value {
        o.value = confidential::Value::from_commitment(&point("08")).unwrap();
    }
    o.nonce = confidential::Nonce::from_commitment(&point("02")).unwrap();
}
fn out0_asset(tx: &mut Transaction, _: &mut Vec<ElementsUtxo>) {
    conf_output(tx, 0, true, false)
}
fn out0_value(tx: &mut Transaction, _: &mut Vec<ElementsUtxo>) {
    conf_output(tx, 0, false, true)
}
fn out1_asset(tx: &mut Transaction, _: &mut Vec<ElementsUtxo>) {
    conf_output(tx, 1, true, false)
}
fn out1_value(tx: &mut Transaction, _: &mut Vec<ElementsUtxo>) {
    conf_output(tx, 1, false, true)
}
fn in_asset(_: &mut Transaction, u: &mut Vec<ElementsUtxo>) {
    u[0].asset = confidential::Asset::from_commitment(&point("0a")).unwrap();
}
fn in_value(_: &mut Transaction, u: &mut Vec<ElementsUtxo>) {
    u[0].value = confidential::Value::from_commitment(&point("08")).unwrap();
}

#[test]
fn confidential_values_are_rejected() {
    let base = build(2, 10, true, 50);
    spend(&base).accepts();
    for edit in [out0_asset, out0_value, out1_asset, out1_value, in_asset, in_value] {
        let mut c = base.clone();
        c.tx.edit = Some(edit);
        spend(&c).rejects();
    }
    // Without change, output 1 is not examined, so a confidential output 1 is not an error.
    let mut c = build(2, 50, false, 50);
    c.tx.outputs.insert(1, Output { asset: BASE, amount: 1, script: vec![0x60] });
    c.tx.edit = Some(out1_value);
    spend(&c).accepts();
}
