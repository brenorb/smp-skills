mod common;
use common::{Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::elements::{Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Deterministic xorshift PRNG (no external crates).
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
    fn bytes32(&mut self) -> [u8; 32] {
        let mut b = [0u8; 32];
        for c in b.iter_mut() {
            *c = self.next() as u8;
        }
        b
    }
    fn script(&mut self) -> Vec<u8> {
        let len = 1 + self.below(40) as usize;
        (0..len).map(|_| self.next() as u8).collect()
    }
}

fn dest(script: &[u8]) -> String {
    format!("0x{}", hex::encode(sha256(script)))
}

fn spend<'a>(script: &[u8], tx: Tx) -> Spend<'a> {
    Spend::new(SOURCE).param("DEST", &dest(script)).tx(tx)
}

fn vault_in(asset: [u8; 32], amount: u64) -> Input {
    Input { asset, amount, ..Default::default() }
}

fn out(asset: [u8; 32], amount: u64, script: &[u8]) -> Output {
    Output { asset, amount, script: script.to_vec() }
}

fn tx(inputs: Vec<Input>, outputs: Vec<Output>) -> Tx {
    Tx { inputs, outputs, ..Default::default() }
}

const S: &[u8] = &[0x52];
const A: [u8; 32] = [1; 32];

#[test]
fn exact_payment_accepted() {
    spend(S, tx(vec![vault_in(A, 100_000)], vec![out(A, 100_000, S)])).accepts();
    // default tx pays 99000 of 100000: not exact, rejected
    spend(S, Tx::default()).rejects();
}

#[test]
fn wrong_amount_rejected() {
    for amt in [0u64, 1, 99_999, 100_001, u64::MAX] {
        spend(S, tx(vec![vault_in(A, 100_000)], vec![out(A, amt, S)])).rejects();
    }
}

#[test]
fn wrong_asset_rejected() {
    let mut b = A;
    b[31] ^= 1;
    spend(S, tx(vec![vault_in(A, 5)], vec![out(b, 5, S)])).rejects();
    let mut b = A;
    b[0] ^= 0x80;
    spend(S, tx(vec![vault_in(A, 5)], vec![out(b, 5, S)])).rejects();
}

#[test]
fn wrong_script_rejected() {
    spend(S, tx(vec![vault_in(A, 5)], vec![out(A, 5, &[0x53])])).rejects();
    spend(S, tx(vec![vault_in(A, 5)], vec![out(A, 5, &[0x52, 0x00])])).rejects();
    spend(S, tx(vec![vault_in(A, 5)], vec![out(A, 5, &[])])).rejects();
}

#[test]
fn output_zero_is_the_one_checked() {
    // correct payment only at output 1 -> reject
    spend(S, tx(vec![vault_in(A, 5)], vec![out(A, 5, &[0x53]), out(A, 5, S)])).rejects();
    // correct at 0, junk after -> accept
    spend(S, tx(vec![vault_in(A, 5)], vec![out(A, 5, S), out(A, 7, &[0x53]), Output::fee(3)])).accepts();
    // no outputs
    spend(S, tx(vec![vault_in(A, 5)], vec![])).rejects();
}

#[test]
fn must_be_input_zero() {
    // vault executes at index 1 though payment matches input 0 / input 1
    let t = Tx { index: 1, ..tx(vec![vault_in(A, 5), vault_in(A, 5)], vec![out(A, 5, S)]) };
    spend(S, t).rejects();
    let t = Tx { index: 1, ..tx(vec![vault_in(A, 5), vault_in(A, 9)], vec![out(A, 9, S)]) };
    spend(S, t).rejects();
    let t = Tx { index: 1, ..tx(vec![vault_in(A, 5), vault_in(A, 9)], vec![out(A, 5, S)]) };
    spend(S, t).rejects();
}

#[test]
fn only_input_zero_matters() {
    let mut other = [3u8; 32];
    other[5] = 9;
    let ins = vec![vault_in(A, 5), Input { asset: other, amount: 77, txid: [9; 32], ..Default::default() }];
    spend(S, tx(ins.clone(), vec![out(A, 5, S)])).accepts();
    spend(S, tx(ins.clone(), vec![out(A, 5, S), Output::fee(0)])).accepts();
    // paying input 1's value/asset instead is wrong
    spend(S, tx(ins.clone(), vec![out(other, 77, S)])).rejects();
    spend(S, tx(ins.clone(), vec![out(A, 77, S)])).rejects();
    spend(S, tx(ins, vec![out(other, 5, S)])).rejects();
    // sum of inputs paid is wrong
    let ins = vec![vault_in(A, 5), vault_in(A, 6)];
    spend(S, tx(ins, vec![out(A, 11, S)])).rejects();
}

#[test]
fn version_locktime_sequence_unrestricted() {
    for (version, locktime, sequence) in [(1u32, 0u32, 0u32), (2, 500, 0xffff_ffff), (3, 1_700_000_000, 1)] {
        let t = Tx {
            version,
            locktime,
            inputs: vec![Input { sequence, ..vault_in(A, 42) }],
            outputs: vec![out(A, 42, S)],
            ..Default::default()
        };
        spend(S, t).accepts();
    }
}

fn conf_output(tx: &mut Transaction, _u: &mut Vec<ElementsUtxo>) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let point = |p: &str| hex::decode(format!("{p}{x}")).unwrap();
    tx.output[0].asset = confidential::Asset::from_commitment(&point("0a")).unwrap();
    tx.output[0].value = confidential::Value::from_commitment(&point("08")).unwrap();
}
fn conf_output_value(tx: &mut Transaction, _u: &mut Vec<ElementsUtxo>) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    tx.output[0].value = confidential::Value::from_commitment(&hex::decode(format!("08{x}")).unwrap()).unwrap();
}
fn conf_output_asset(tx: &mut Transaction, _u: &mut Vec<ElementsUtxo>) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    tx.output[0].asset = confidential::Asset::from_commitment(&hex::decode(format!("0a{x}")).unwrap()).unwrap();
}
fn conf_input_value(_t: &mut Transaction, u: &mut Vec<ElementsUtxo>) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    u[0].value = confidential::Value::from_commitment(&hex::decode(format!("08{x}")).unwrap()).unwrap();
}
fn conf_input_asset(_t: &mut Transaction, u: &mut Vec<ElementsUtxo>) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    u[0].asset = confidential::Asset::from_commitment(&hex::decode(format!("0a{x}")).unwrap()).unwrap();
}

#[test]
fn confidential_values_rejected() {
    for edit in [conf_output, conf_output_value, conf_output_asset, conf_input_value, conf_input_asset] {
        let t = Tx { edit: Some(edit), ..tx(vec![vault_in(A, 5)], vec![out(A, 5, S)]) };
        spend(S, t).rejects();
    }
}

#[test]
fn dest_param_is_the_script_hash() {
    // a different DEST rejects the same transaction
    let t = tx(vec![vault_in(A, 5)], vec![out(A, 5, S)]);
    spend(&[0x53], t.clone()).rejects();
    // DEST equal to hash of the *script bytes*, not of something else (e.g. double hash)
    let p = format!("0x{}", hex::encode(sha256(&sha256(S))));
    Spend::new(SOURCE).param("DEST", &p).tx(t).rejects();
}

#[test]
fn fuzz_random_spends() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for _ in 0..150 {
        let asset = rng.bytes32();
        let amount = match rng.below(4) {
            0 => 0,
            1 => u64::MAX,
            2 => rng.below(1000),
            _ => rng.next(),
        };
        let script = rng.script();
        let mut inputs = vec![vault_in(asset, amount)];
        for _ in 0..rng.below(3) {
            inputs.push(Input {
                txid: rng.bytes32(),
                asset: if rng.below(2) == 0 { asset } else { rng.bytes32() },
                amount: rng.next(),
                script: rng.script(),
                ..Default::default()
            });
        }
        let mut tail = vec![];
        for _ in 0..rng.below(3) {
            tail.push(out(rng.bytes32(), rng.next(), &rng.script()));
        }
        let version = rng.below(4) as u32;
        let build = |first: Output| {
            let mut o = vec![first];
            o.extend(tail.clone());
            Tx {
                version,
                locktime: 0,
                inputs: inputs.clone(),
                outputs: o,
                ..Default::default()
            }
        };
        // valid
        spend(&script, build(out(asset, amount, &script))).accepts();
        // wrong amount
        let delta = 1 + rng.below(5);
        let bad_amount = if rng.below(2) == 0 { amount.wrapping_add(delta) } else { amount.wrapping_sub(delta) };
        spend(&script, build(out(asset, bad_amount, &script))).rejects();
        // wrong asset
        let mut a2 = asset;
        a2[rng.below(32) as usize] ^= 1 << rng.below(8);
        spend(&script, build(out(a2, amount, &script))).rejects();
        // wrong script
        let mut s2 = script.clone();
        if rng.below(2) == 0 {
            let i = rng.below(s2.len() as u64) as usize;
            s2[i] ^= 1 << rng.below(8);
        } else {
            s2.push(rng.next() as u8);
        }
        spend(&script, build(out(asset, amount, &s2))).rejects();
        // not at index 0
        let mut t = build(out(asset, amount, &script));
        if inputs.len() > 1 {
            t.index = 1 + rng.below(inputs.len() as u64 - 1) as usize;
            spend(&script, t).rejects();
        }
        // correct payment moved to output 1
        let mut t = build(out(asset, bad_amount, &script));
        t.outputs.insert(1, out(asset, amount, &script));
        spend(&script, t).rejects();
    }
}
