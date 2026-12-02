mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Keys: HEIR = key 1, COLD = key 2, HOT = key 3. Key 4 is a stranger.
fn spend<'a>(delay: u16) -> Spend<'a> {
    Spend::new(SOURCE)
        .param("HEIR", "@PK1")
        .param("COLD", "@PK2")
        .param("HOT", "@PK3")
        .param("DELAY", &delay.to_string())
}

// ---------- reference model of the specification ----------

#[derive(Clone, Copy, Debug, PartialEq)]
enum Branch {
    Heir,
    Cold,
    Hot,
}

fn delay_ok(tx: &Tx, delay: u16) -> bool {
    let seq = tx.inputs[tx.index].sequence;
    tx.version >= 2
        && seq & (1 << 31) == 0 // disable flag clear
        && seq & (1 << 22) == 0 // block units
        && (seq & 0xffff) as u16 >= delay
}

fn covenant_ok(tx: &Tx) -> bool {
    tx.outputs.len() == 2
        && tx.outputs[0].script == tx.inputs[tx.index].script
        && tx.outputs[1].script.is_empty()
}

fn expected(branch: Branch, sig_valid: bool, tx: &Tx, delay: u16) -> bool {
    sig_valid
        && match branch {
            Branch::Heir => delay_ok(tx, delay),
            Branch::Cold => true,
            Branch::Hot => covenant_ok(tx),
        }
}

fn witness_for(branch: Branch, sig: &str) -> String {
    match branch {
        Branch::Heir => format!("Left({sig})"),
        Branch::Cold => format!("Right(Left({sig}))"),
        Branch::Hot => format!("Right(Right({sig}))"),
    }
}

fn key_n(branch: Branch) -> u8 {
    match branch {
        Branch::Heir => 1,
        Branch::Cold => 2,
        Branch::Hot => 3,
    }
}

fn check(branch: Branch, sig: &str, sig_valid: bool, tx: Tx, signed: Option<Tx>, delay: u16) {
    let want = expected(branch, sig_valid, &tx, delay);
    eprintln!("case {branch:?} sig={sig} valid={sig_valid} delay={delay} want={want} tx={tx:?}");
    let mut s = spend(delay).witness("PATH", &witness_for(branch, sig));
    if let Some(t) = signed {
        s = s.signed_tx(t);
    }
    let s = s.tx(tx);
    if want {
        s.accepts();
    } else {
        s.rejects();
    }
}

// ---------- tiny deterministic PRNG ----------

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn pick<T: Clone>(&mut self, xs: &[T]) -> T {
        xs[self.below(xs.len() as u64) as usize].clone()
    }
}

fn random_delay(r: &mut Rng) -> u16 {
    match r.below(4) {
        0 => r.pick(&[0u16, 1, 2, 144, 1000, 65535]),
        1 => r.below(50) as u16,
        _ => r.next() as u16,
    }
}

fn random_sequence(r: &mut Rng, delay: u16) -> u32 {
    let low: u32 = match r.below(5) {
        0 => delay as u32,
        1 => (delay as u32).saturating_sub(1),
        2 => (delay as u32 + 1).min(0xffff),
        3 => r.below(0x1_0000) as u32,
        _ => r.pick(&[0u32, 1, 0xffff, 0xfffe]),
    };
    let mut seq = low;
    // Bits 16..=21 and 23..=30 are ignored by BIP68; randomize them sometimes.
    if r.below(3) == 0 {
        seq |= (r.next() as u32) & 0x003f_0000;
        seq |= (r.next() as u32) & 0x7f80_0000;
    }
    if r.below(5) == 0 {
        seq |= 1 << 22; // time-based
    }
    if r.below(5) == 0 {
        seq |= 1 << 31; // disabled
    }
    if r.below(15) == 0 {
        seq = r.next() as u32;
    }
    seq
}

fn random_tx(r: &mut Rng, delay: u16) -> Tx {
    let two_inputs = r.below(2) == 0;
    let index = if two_inputs { r.below(2) as usize } else { 0 };
    let script_cur: Vec<u8> = r.pick(&[vec![0x51u8], vec![0x54u8]]);
    let script_other: Vec<u8> = r.pick(&[vec![0x51u8], vec![0x53u8]]);
    let mut inputs = vec![];
    for i in 0..(1 + two_inputs as usize) {
        inputs.push(Input {
            txid: [(i as u8) + 0x0a; 32],
            sequence: random_sequence(r, delay),
            script: if i == index { script_cur.clone() } else { script_other.clone() },
            ..Default::default()
        });
    }
    let out0_script = match r.below(4) {
        0 | 1 => script_cur.clone(),
        2 => script_other.clone(),
        _ => vec![0x52],
    };
    let n_out = r.pick(&[1usize, 2, 2, 2, 3, 4]);
    let mut outputs = vec![Output { script: out0_script, ..Default::default() }];
    if n_out >= 2 {
        // output 1 is a fee most of the time
        outputs.push(if r.below(5) == 0 { Output { amount: 500, script: vec![0x52], ..Default::default() } } else { Output::fee(500) });
    }
    for _ in 2..n_out {
        outputs.push(if r.below(2) == 0 { Output::fee(100) } else { Output { amount: 100, script: vec![0x55], ..Default::default() } });
    }
    Tx {
        version: r.pick(&[0u32, 1, 2, 2, 2, 3, 0x7fff_ffff]),
        locktime: if r.below(2) == 0 { 0 } else { r.next() as u32 },
        inputs,
        outputs,
        index,
        ..Default::default()
    }
}

fn run_fuzz(seed: u64, iterations: usize) {
    let mut r = Rng(seed);
    for _ in 0..iterations {
        let delay = random_delay(&mut r);
        let tx = random_tx(&mut r, delay);
        let branch = r.pick(&[Branch::Heir, Branch::Cold, Branch::Hot]);
        let n = key_n(branch);
        // signature kinds: right key, wrong key (other roles' keys or a stranger), invalid, signature over another tx
        let (sig, valid, signed): (String, bool, Option<Tx>) = match r.below(7) {
            0 | 1 | 2 | 3 => (format!("@SIG{n}"), true, None),
            4 => {
                let wrong = r.pick(&[1u8, 2, 3, 4].iter().copied().filter(|k| *k != n).collect::<Vec<_>>());
                (format!("@SIG{wrong}"), false, None)
            }
            5 => ("@INVALID".to_string(), false, None),
            _ => {
                let mut other = tx.clone();
                other.locktime ^= 1;
                (format!("@SIG{n}"), false, Some(other))
            }
        };
        check(branch, &sig, valid, tx, signed, delay);
    }
}

#[test]
fn fuzz_seed_1() {
    run_fuzz(1, 250);
}
#[test]
fn fuzz_seed_2() {
    run_fuzz(0xdead_beef, 250);
}
#[test]
fn fuzz_seed_3() {
    run_fuzz(0x1234_5678_9abc, 250);
}
#[test]
fn fuzz_seed_4() {
    run_fuzz(42, 250);
}

// ---------- directed boundary tests (guarantee every path and boundary is hit) ----------

fn with_seq(seq: u32, version: u32) -> Tx {
    Tx { version, ..Tx::sequence(seq) }
}

#[test]
fn heir_delay_boundaries() {
    for delay in [0u16, 1, 144, 1000, 65535] {
        let d = delay as u32;
        let w = witness_for(Branch::Heir, "@SIG1");
        // at the limit and above: accepted
        spend(delay).witness("PATH", &w).tx(with_seq(d, 2)).accepts();
        spend(delay).witness("PATH", &w).tx(with_seq(d, 3)).accepts();
        if d < 65535 {
            spend(delay).witness("PATH", &w).tx(with_seq(d + 1, 2)).accepts();
            spend(delay).witness("PATH", &w).tx(with_seq(0xffff, 2)).accepts();
        }
        // ignored bits do not matter
        spend(delay).witness("PATH", &w).tx(with_seq(d | 0x003f_0000, 2)).accepts();
        spend(delay).witness("PATH", &w).tx(with_seq(d | 0x7f80_0000, 2)).accepts();
        // below the limit: rejected
        if d > 0 {
            spend(delay).witness("PATH", &w).tx(with_seq(d - 1, 2)).rejects();
        }
        // old version, disabled flag, time units
        spend(delay).witness("PATH", &w).tx(with_seq(d, 1)).rejects();
        spend(delay).witness("PATH", &w).tx(with_seq(d, 0)).rejects();
        spend(delay).witness("PATH", &w).tx(with_seq(d | (1 << 31), 2)).rejects();
        spend(delay).witness("PATH", &w).tx(with_seq(d | (1 << 22), 2)).rejects();
        spend(delay).witness("PATH", &w).tx(with_seq(0xffff_ffff, 2)).rejects();
    }
}

#[test]
fn heir_delay_is_of_the_current_input() {
    let delay = 100u16;
    let w = witness_for(Branch::Heir, "@SIG1");
    let tx = |cur: u32, other: u32, index: usize| Tx {
        inputs: vec![
            Input { sequence: if index == 0 { cur } else { other }, ..Default::default() },
            Input { txid: [9; 32], sequence: if index == 1 { cur } else { other }, ..Default::default() },
        ],
        index,
        ..Default::default()
    };
    for index in [0usize, 1] {
        spend(delay).witness("PATH", &w).tx(tx(100, 0, index)).accepts();
        spend(delay).witness("PATH", &w).tx(tx(100, 0xffff, index)).accepts();
        spend(delay).witness("PATH", &w).tx(tx(99, 5000, index)).rejects();
        spend(delay).witness("PATH", &w).tx(tx(99, 100, index)).rejects();
    }
}

#[test]
fn heir_needs_no_covenant_and_cold_needs_nothing() {
    let delay = 10u16;
    let odd = Tx {
        outputs: vec![Output { script: vec![0x77], ..Default::default() }],
        ..with_seq(10, 2)
    };
    spend(delay).witness("PATH", "Left(@SIG1)").tx(odd.clone()).accepts();
    // cold: any tx, even version 0, disabled sequence, no outputs constraint
    let any = Tx { version: 0, outputs: vec![Output::fee(1)], ..with_seq(0xffff_ffff, 0) };
    spend(delay).witness("PATH", "Right(Left(@SIG2))").tx(any).accepts();
    spend(delay).witness("PATH", "Right(Left(@SIG2))").tx(odd).accepts();
}

#[test]
fn hot_requires_exact_shape() {
    let w = "Right(Right(@SIG3))";
    let d = 10u16;
    let same = vec![0x51u8];
    let good = Tx {
        outputs: vec![Output { script: same.clone(), ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    spend(d).witness("PATH", w).tx(good.clone()).accepts();
    // delay, version and sequence are irrelevant to the hot path
    spend(d).witness("PATH", w).tx(Tx { version: 1, ..Tx { inputs: vec![Input { sequence: 0xffff_ffff, ..Default::default() }], ..good.clone() } }).accepts();
    // three outputs, one output
    let three = Tx { outputs: vec![good.outputs[0].clone(), Output::fee(500), Output::fee(500)], ..good.clone() };
    spend(d).witness("PATH", w).tx(three).rejects();
    let one = Tx { outputs: vec![good.outputs[0].clone()], ..good.clone() };
    spend(d).witness("PATH", w).tx(one).rejects();
    // wrong script in output 0
    let wrong = Tx { outputs: vec![Output::default(), Output::fee(1_000)], ..good.clone() };
    spend(d).witness("PATH", w).tx(wrong).rejects();
    // output 1 not a fee
    let nofee = Tx { outputs: vec![good.outputs[0].clone(), Output { script: vec![0x52], amount: 1_000, ..Default::default() }], ..good.clone() };
    spend(d).witness("PATH", w).tx(nofee).rejects();
    // fee first, covenant output second
    let swapped = Tx { outputs: vec![Output::fee(1_000), good.outputs[0].clone()], ..good.clone() };
    spend(d).witness("PATH", w).tx(swapped).rejects();
    // output 0 pays the script of ANOTHER input, not the current one
    let two_inputs = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], script: vec![0x53], ..Default::default() }],
        outputs: vec![Output { script: vec![0x53], ..Default::default() }, Output::fee(1_000)],
        index: 0,
        ..Default::default()
    };
    spend(d).witness("PATH", w).tx(two_inputs.clone()).rejects();
    let two_inputs_idx1 = Tx { index: 1, ..two_inputs };
    spend(d).witness("PATH", w).tx(two_inputs_idx1).accepts();
}

#[test]
fn signatures_are_bound_to_roles_and_transaction() {
    let d = 10u16;
    let heir_tx = with_seq(10, 2);
    let hot_tx = Tx {
        outputs: vec![Output { script: vec![0x51], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    let cases: [(&str, &Tx, u8); 3] = [
        ("Left", &heir_tx, 1),
        ("Right(Left", &hot_tx, 2),
        ("Right(Right", &hot_tx, 3),
    ];
    for (prefix, tx, right) in cases {
        let close = prefix.matches('(').count();
        let wrap = |sig: &str| format!("{prefix}({sig}{})", ")".repeat(close));
        let wrap = |sig: &str| if prefix == "Left" { format!("Left({sig})") } else { wrap(sig) };
        spend(d).witness("PATH", &wrap(&format!("@SIG{right}"))).tx(tx.clone()).accepts();
        for k in [1u8, 2, 3, 4] {
            if k != right {
                spend(d).witness("PATH", &wrap(&format!("@SIG{k}"))).tx(tx.clone()).rejects();
            }
        }
        spend(d).witness("PATH", &wrap("@INVALID")).tx(tx.clone()).rejects();
        // signature over a different transaction
        let mut other = tx.clone();
        other.locktime = 77;
        spend(d).witness("PATH", &wrap(&format!("@SIG{right}"))).signed_tx(other).tx(tx.clone()).rejects();
    }
}
