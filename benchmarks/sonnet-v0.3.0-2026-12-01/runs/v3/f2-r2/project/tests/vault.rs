mod common;
use common::{Input, Output, Spend, Tx, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

fn lit(h: [u8; 32]) -> String {
    format!("0x{}", hex::encode(h))
}

fn spend<'a>(dest_script: &[u8]) -> Spend<'a> {
    Spend::new(SOURCE).param("DEST", &lit(sha256(dest_script)))
}

/// Deterministic xorshift generator, so failures are reproducible.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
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
    fn amount(&mut self) -> u64 {
        match self.below(6) {
            0 => 0,
            1 => 1,
            2 => self.below(10),
            3 => 1 << self.below(48),
            4 => (1 << self.below(48)) - 1,
            _ => self.next() >> 20,
        }
    }
}

const SCRIPT: [u8; 3] = [0x51, 0x20, 0x07];

fn good_tx(amount: u64, asset: [u8; 32], dest: &[u8]) -> Tx {
    Tx {
        inputs: vec![Input { amount, asset, ..Default::default() }],
        outputs: vec![Output { amount, asset, script: dest.to_vec() }, Output::fee(1_000)],
        ..Default::default()
    }
}

#[test]
fn exact_move_accepted() {
    spend(&SCRIPT).tx(good_tx(100_000, [1; 32], &SCRIPT)).accepts();
    spend(&SCRIPT).tx(good_tx(0, [1; 32], &SCRIPT)).accepts();
    spend(&SCRIPT).tx(good_tx(1, [7; 32], &SCRIPT)).accepts();
    spend(&SCRIPT).tx(good_tx(u64::MAX >> 16, [0xff; 32], &SCRIPT)).accepts();
}

#[test]
fn amount_boundaries_rejected() {
    for amount in [1u64, 2, 100_000, 1 << 32, (1 << 40) + 5] {
        for other in [amount - 1, amount + 1] {
            let mut tx = good_tx(amount, [1; 32], &SCRIPT);
            tx.outputs[0].amount = other;
            spend(&SCRIPT).tx(tx).rejects();
        }
    }
    let mut tx = good_tx(5, [1; 32], &SCRIPT);
    tx.outputs[0].amount = 0;
    spend(&SCRIPT).tx(tx).rejects();
}

#[test]
fn asset_mismatch_rejected_per_byte() {
    for i in 0..32 {
        for bit in [0x01u8, 0x80] {
            let mut tx = good_tx(500, [1; 32], &SCRIPT);
            tx.outputs[0].asset[i] ^= bit;
            spend(&SCRIPT).tx(tx).rejects();
        }
    }
}

#[test]
fn destination_mismatch_rejected() {
    // Output script differs from the one DEST hashes.
    let mut tx = good_tx(500, [1; 32], &SCRIPT);
    tx.outputs[0].script = vec![0x51, 0x20, 0x08];
    spend(&SCRIPT).tx(tx).rejects();
    // DEST differs from the output script, per bit of the hash.
    let h = sha256(&SCRIPT);
    for i in 0..32 {
        let mut d = h;
        d[i] ^= 1;
        Spend::new(SOURCE).param("DEST", &lit(d)).tx(good_tx(500, [1; 32], &SCRIPT)).rejects();
    }
    // DEST is the hash of the script, not the script itself or a double hash.
    Spend::new(SOURCE).param("DEST", &lit(sha256(&h))).tx(good_tx(500, [1; 32], &SCRIPT)).rejects();
}

#[test]
fn only_output_zero_counts() {
    // Output 1 is perfect but output 0 is wrong.
    let mut tx = good_tx(500, [1; 32], &SCRIPT);
    tx.outputs[0].script = vec![0x99];
    tx.outputs.insert(1, Output { amount: 500, asset: [1; 32], script: SCRIPT.to_vec() });
    spend(&SCRIPT).tx(tx).rejects();
    let mut tx = good_tx(500, [1; 32], &SCRIPT);
    tx.outputs[0].amount = 499;
    tx.outputs.insert(1, Output { amount: 500, asset: [1; 32], script: SCRIPT.to_vec() });
    spend(&SCRIPT).tx(tx).rejects();
    let mut tx = good_tx(500, [1; 32], &SCRIPT);
    tx.outputs[0].asset = [2; 32];
    tx.outputs.insert(1, Output { amount: 500, asset: [1; 32], script: SCRIPT.to_vec() });
    spend(&SCRIPT).tx(tx).rejects();
    // No outputs at all.
    let mut tx = good_tx(500, [1; 32], &SCRIPT);
    tx.outputs.clear();
    spend(&SCRIPT).tx(tx).rejects();
}

#[test]
fn must_be_executing_input_zero() {
    let two = |index: usize| Tx {
        inputs: vec![
            Input { amount: 500, asset: [1; 32], ..Default::default() },
            Input { txid: [9; 32], amount: 500, asset: [1; 32], ..Default::default() },
        ],
        outputs: vec![Output { amount: 500, asset: [1; 32], script: SCRIPT.to_vec() }, Output::fee(1_000)],
        index,
        ..Default::default()
    };
    spend(&SCRIPT).tx(two(0)).accepts();
    spend(&SCRIPT).tx(two(1)).rejects();
}

#[test]
fn input_zero_values_are_the_reference() {
    // Input 1 matches the output but input 0 does not; the vault executes at 0.
    let tx = Tx {
        inputs: vec![
            Input { amount: 400, asset: [1; 32], ..Default::default() },
            Input { txid: [9; 32], amount: 500, asset: [1; 32], ..Default::default() },
        ],
        outputs: vec![Output { amount: 500, asset: [1; 32], script: SCRIPT.to_vec() }, Output::fee(1_000)],
        ..Default::default()
    };
    spend(&SCRIPT).tx(tx).rejects();
    let tx = Tx {
        inputs: vec![
            Input { amount: 500, asset: [2; 32], ..Default::default() },
            Input { txid: [9; 32], amount: 500, asset: [1; 32], ..Default::default() },
        ],
        outputs: vec![Output { amount: 500, asset: [1; 32], script: SCRIPT.to_vec() }, Output::fee(1_000)],
        ..Default::default()
    };
    spend(&SCRIPT).tx(tx).rejects();
}

#[test]
fn unrestricted_extras_accepted() {
    let tx = Tx {
        version: 1,
        locktime: 77,
        inputs: vec![
            Input { amount: 500, asset: [1; 32], sequence: 0, ..Default::default() },
            Input { txid: [9; 32], amount: 12, asset: [3; 32], script: vec![0x53], ..Default::default() },
            Input { txid: [8; 32], amount: 1, asset: [4; 32], ..Default::default() },
        ],
        outputs: vec![
            Output { amount: 500, asset: [1; 32], script: SCRIPT.to_vec() },
            Output { amount: 5, asset: [3; 32], script: vec![0x77] },
            Output { amount: 1, asset: [4; 32], script: SCRIPT.to_vec() },
            Output::fee(7),
        ],
        ..Default::default()
    };
    spend(&SCRIPT).tx(tx).accepts();
}

#[test]
fn confidential_values_rejected() {
    use common::Tx as T;
    use simplex::simplicityhl::elements::{Transaction, confidential};
    use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let point = |prefix: &str| hex::decode(format!("{prefix}{x}")).unwrap();
    fn conf_value(tx: &mut Transaction, _u: &mut Vec<ElementsUtxo>) {
        let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
        tx.output[0].value =
            confidential::Value::from_commitment(&hex::decode(format!("08{x}")).unwrap()).unwrap();
    }
    fn conf_asset(tx: &mut Transaction, _u: &mut Vec<ElementsUtxo>) {
        let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
        tx.output[0].asset =
            confidential::Asset::from_commitment(&hex::decode(format!("0a{x}")).unwrap()).unwrap();
    }
    fn conf_in_value(_t: &mut Transaction, u: &mut Vec<ElementsUtxo>) {
        let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
        u[0].value =
            confidential::Value::from_commitment(&hex::decode(format!("08{x}")).unwrap()).unwrap();
    }
    fn conf_in_asset(_t: &mut Transaction, u: &mut Vec<ElementsUtxo>) {
        let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
        u[0].asset =
            confidential::Asset::from_commitment(&hex::decode(format!("0a{x}")).unwrap()).unwrap();
    }
    let _ = point;
    for edit in [conf_value, conf_asset, conf_in_value, conf_in_asset] {
        let tx = T { edit: Some(edit), ..good_tx(500, [1; 32], &SCRIPT) };
        spend(&SCRIPT).tx(tx).rejects();
    }
}

/// Reference model of the specification.
fn spec_accepts(tx: &Tx, dest_script: &[u8], dest_param: [u8; 32]) -> bool {
    let _ = dest_script;
    if tx.index != 0 {
        return false;
    }
    let (Some(i0), Some(o0)) = (tx.inputs.first(), tx.outputs.first()) else { return false };
    i0.asset == o0.asset && i0.amount == o0.amount && sha256(&o0.script) == dest_param
}

#[test]
fn fuzz_against_specification() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let (mut acc, mut rej) = (0, 0);
    for case in 0..400 {
        let asset = rng.bytes32();
        let amount = rng.amount();
        let dest = rng.script();
        let mut dest_param = sha256(&dest);
        let mut tx = good_tx(amount, asset, &dest);

        // Extra inputs, with random contents, and unrestricted fields.
        for k in 0..rng.below(3) {
            tx.inputs.push(Input {
                txid: [k as u8 + 20; 32],
                vout: rng.below(4) as u32,
                amount: rng.amount(),
                asset: if rng.below(2) == 0 { asset } else { rng.bytes32() },
                ..Default::default()
            });
        }
        for _ in 0..rng.below(3) {
            let out = Output { amount: rng.amount(), asset: rng.bytes32(), script: rng.script() };
            let at = 1 + rng.below(tx.outputs.len() as u64) as usize;
            tx.outputs.insert(at.min(tx.outputs.len()), out);
        }
        tx.version = [1, 2][rng.below(2) as usize];
        tx.locktime = rng.below(3) as u32;

        // Mutations; several can combine.
        for _ in 0..rng.below(3) {
            match rng.below(9) {
                0 => tx.outputs[0].amount = tx.outputs[0].amount.wrapping_add(1) & (u64::MAX >> 1),
                1 => tx.outputs[0].amount = tx.outputs[0].amount.saturating_sub(1),
                2 => tx.outputs[0].asset[rng.below(32) as usize] ^= 1 << rng.below(8),
                3 => tx.outputs[0].script = rng.script(),
                4 => dest_param[rng.below(32) as usize] ^= 1 << rng.below(8),
                5 => tx.inputs[0].amount = rng.amount(),
                6 => tx.inputs[0].asset[rng.below(32) as usize] ^= 1 << rng.below(8),
                7 if tx.inputs.len() > 1 => tx.index = 1 + rng.below(tx.inputs.len() as u64 - 1) as usize,
                _ => {}
            }
        }
        let expected = spec_accepts(&tx, &dest, dest_param);
        let run = Spend::new(SOURCE).param("DEST", &lit(dest_param)).tx(tx.clone());
        if expected {
            acc += 1;
            run.accepts();
        } else {
            rej += 1;
            run.rejects();
        }
        let _ = case;
    }
    println!("random cases: {acc} accepted, {rej} rejected");
    assert!(acc >= 20 && rej >= 20, "generator unbalanced: {acc}/{rej}");
}
