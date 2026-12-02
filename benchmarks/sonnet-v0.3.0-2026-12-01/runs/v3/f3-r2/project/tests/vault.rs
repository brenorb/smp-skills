mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Keys: HEIR=PK1, COLD=PK2, HOT=PK3. SIGn is signed by secret n over sig_all_hash.
const DELAY: u16 = 100;

fn base(delay: u16) -> Spend<'static> {
    Spend::new(SOURCE)
        .param("HEIR", "@PK1")
        .param("COLD", "@PK2")
        .param("HOT", "@PK3")
        .param("DELAY", &delay.to_string())
}

fn with(path: &str, tx: Tx) -> Spend<'static> {
    base(DELAY).witness("PATH", path).tx(tx)
}

fn heir(sig: &str) -> String { format!("Left({sig})") }
fn cold(sig: &str) -> String { format!("Right(Left({sig}))") }
fn hot(sig: &str) -> String { format!("Right(Right({sig}))") }

/// A transaction satisfying the hot-key covenant (script 0x51 of the input is reused by output 0).
fn covenant_tx() -> Tx {
    Tx { outputs: vec![Output { script: vec![0x51], ..Default::default() }, Output::fee(1_000)], ..Default::default() }
}

fn seq_tx(version: u32, sequence: u32) -> Tx {
    Tx { version, ..Tx::sequence(sequence) }
}

// ---------- heir path ----------

#[test]
fn heir_delay_boundaries() {
    let p = heir("@SIG1");
    with(&p, seq_tx(2, DELAY as u32 - 1)).rejects();
    with(&p, seq_tx(2, DELAY as u32)).accepts();
    with(&p, seq_tx(2, DELAY as u32 + 1)).accepts();
    with(&p, seq_tx(2, 0xffff)).accepts();
    with(&p, seq_tx(2, 0)).rejects();
}

#[test]
fn heir_version_boundaries() {
    let p = heir("@SIG1");
    with(&p, seq_tx(0, DELAY as u32)).rejects();
    with(&p, seq_tx(1, DELAY as u32)).rejects();
    with(&p, seq_tx(2, DELAY as u32)).accepts();
    with(&p, seq_tx(3, DELAY as u32)).accepts();
}

#[test]
fn heir_sequence_flags() {
    let p = heir("@SIG1");
    with(&p, seq_tx(2, (1 << 31) | DELAY as u32)).rejects(); // disable flag
    with(&p, seq_tx(2, 0xffff_ffff)).rejects(); // final
    with(&p, seq_tx(2, (1 << 22) | DELAY as u32)).rejects(); // time units
    with(&p, seq_tx(2, (1 << 22) | 0xffff)).rejects();
}

#[test]
fn heir_needs_heir_signature() {
    let ok = seq_tx(2, DELAY as u32);
    for bad in ["@SIG2", "@SIG3", "@SIG4", "@INVALID"] {
        with(&heir(bad), ok.clone()).rejects();
    }
    with(&heir("@SIG1"), ok).accepts();
}

#[test]
fn heir_signature_covers_sequence_and_version() {
    let p = heir("@SIG1");
    base(DELAY).witness("PATH", &p).signed_tx(seq_tx(2, DELAY as u32)).tx(seq_tx(2, DELAY as u32 + 1)).rejects();
    base(DELAY).witness("PATH", &p).signed_tx(seq_tx(2, DELAY as u32)).tx(seq_tx(3, DELAY as u32)).rejects();
}

#[test]
fn heir_other_input_delay_does_not_count() {
    let p = heir("@SIG1");
    let tx = Tx {
        inputs: vec![
            Input { sequence: 1, ..Default::default() },
            Input { sequence: 5000, txid: [9; 32], ..Default::default() },
        ],
        index: 0,
        ..Default::default()
    };
    with(&p, tx).rejects();
    let tx = Tx {
        inputs: vec![
            Input { sequence: 5000, ..Default::default() },
            Input { sequence: 1, txid: [9; 32], ..Default::default() },
        ],
        index: 0,
        ..Default::default()
    };
    with(&p, tx.clone()).accepts();
    with(&p, Tx { index: 1, ..tx }).rejects();
}

#[test]
fn heir_has_no_output_restrictions() {
    let tx = Tx {
        outputs: vec![Output { amount: 5, ..Default::default() }, Output { amount: 6, ..Default::default() }, Output::fee(7)],
        locktime: 77,
        ..seq_tx(2, DELAY as u32)
    };
    with(&heir("@SIG1"), tx).accepts();
}

#[test]
fn delay_parameter_extremes() {
    let p = heir("@SIG1");
    base(0).witness("PATH", &p).tx(seq_tx(2, 0)).accepts();
    base(0).witness("PATH", &p).tx(seq_tx(1, 0)).rejects();
    base(0xffff).witness("PATH", &p).tx(seq_tx(2, 0xffff)).accepts();
    base(0xffff).witness("PATH", &p).tx(seq_tx(2, 0xfffe)).rejects();
}

// ---------- cold path ----------

#[test]
fn cold_key_unconditional() {
    let p = cold("@SIG2");
    with(&p, Tx::default()).accepts();
    with(&p, seq_tx(0, 0xffff_ffff)).accepts();
    with(&p, seq_tx(1, 0)).accepts();
    with(&p, covenant_tx()).accepts();
    with(&p, Tx { outputs: vec![Output::fee(1)], ..Default::default() }).accepts();
    with(&p, Tx { outputs: vec![Output::default(); 4], ..Default::default() }).accepts();
}

#[test]
fn cold_needs_cold_signature() {
    for bad in ["@SIG1", "@SIG3", "@SIG4", "@INVALID"] {
        with(&cold(bad), Tx::default()).rejects();
    }
}

// ---------- hot path ----------

#[test]
fn hot_accepts_exact_covenant() {
    let p = hot("@SIG3");
    with(&p, covenant_tx()).accepts();
    // Unrestricted: amounts, version, sequence, locktime, extra inputs, assets.
    let t = Tx {
        version: 1,
        locktime: 9,
        inputs: vec![
            Input { sequence: 0, ..Default::default() },
            Input { txid: [7; 32], script: vec![0x77], ..Default::default() },
        ],
        outputs: vec![Output { amount: 1, asset: [4; 32], script: vec![0x51] }, Output::fee(5)],
        ..Default::default()
    };
    with(&p, t).accepts();
}

#[test]
fn hot_covenant_follows_current_input_script() {
    let p = hot("@SIG3");
    let inputs = vec![
        Input { script: vec![0x51], ..Default::default() },
        Input { txid: [7; 32], script: vec![0x53], ..Default::default() },
    ];
    let mk = |index: usize, s: u8| Tx {
        inputs: inputs.clone(),
        index,
        outputs: vec![Output { script: vec![s], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    with(&p, mk(0, 0x51)).accepts();
    with(&p, mk(0, 0x53)).rejects();
    with(&p, mk(1, 0x53)).accepts();
    with(&p, mk(1, 0x51)).rejects();
}

#[test]
fn hot_covenant_rejections() {
    let p = hot("@SIG3");
    let s51 = || Output { script: vec![0x51], ..Default::default() };
    // wrong output count
    with(&p, Tx { outputs: vec![s51()], ..Default::default() }).rejects();
    with(&p, Tx { outputs: vec![], ..Default::default() }).rejects();
    with(&p, Tx { outputs: vec![s51(), Output::fee(1), Output::fee(2)], ..Default::default() }).rejects();
    with(&p, Tx { outputs: vec![s51(), Output::fee(1), s51()], ..Default::default() }).rejects();
    // output 0 wrong script / fee
    with(&p, Tx { outputs: vec![Output::default(), Output::fee(1)], ..Default::default() }).rejects();
    with(&p, Tx { outputs: vec![Output::fee(1), Output::fee(1)], ..Default::default() }).rejects();
    // output 1 not a fee
    with(&p, Tx { outputs: vec![s51(), s51()], ..Default::default() }).rejects();
    with(&p, Tx { outputs: vec![s51(), Output::default()], ..Default::default() }).rejects();
    // fee first, payment second
    with(&p, Tx { outputs: vec![Output::fee(1), s51()], ..Default::default() }).rejects();
}

#[test]
fn hot_needs_hot_signature() {
    for bad in ["@SIG1", "@SIG2", "@SIG4", "@INVALID"] {
        with(&hot(bad), covenant_tx()).rejects();
    }
}

#[test]
fn hot_signature_covers_outputs() {
    let changed = Tx { outputs: vec![Output { script: vec![0x51], amount: 98_000, ..Default::default() }, Output::fee(2_000)], ..Default::default() };
    base(DELAY).witness("PATH", &hot("@SIG3")).signed_tx(covenant_tx()).tx(changed).rejects();
}

// ---------- paths are separate: a key does not work on another path ----------

#[test]
fn keys_cannot_cross_paths() {
    let good_for_all = Tx { ..seq_tx(2, DELAY as u32) };
    // heir key on cold/hot, cold key on heir/hot, hot key on heir/cold
    with(&cold("@SIG1"), good_for_all.clone()).rejects();
    with(&hot("@SIG1"), covenant_tx()).rejects();
    with(&heir("@SIG2"), good_for_all.clone()).rejects();
    with(&hot("@SIG2"), covenant_tx()).rejects();
    with(&heir("@SIG3"), good_for_all.clone()).rejects();
    with(&cold("@SIG3"), good_for_all).rejects();
}

// ---------- fuzz: random transactions against an independent model of the spec ----------

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) ^ (self.0 << 7)
    }
    fn below(&mut self, n: u64) -> u64 { self.next() % n }
    fn pick<T: Clone>(&mut self, xs: &[T]) -> T { xs[self.below(xs.len() as u64) as usize].clone() }
}

fn fuzz(seed: u64, rounds: usize) {
    let mut rng = Rng(seed);
    for round in 0..rounds {
        let delay = rng.pick(&[0u16, 1, 2, 100, 1000, 0xfffe, 0xffff]);
        let interesting = [
            0u32, 1, delay as u32, (delay as u32).wrapping_sub(1) & 0xffff, (delay as u32 + 1).min(0xffff), 0xffff,
            0x8000_0000 | delay as u32, 0x0040_0000 | delay as u32, 0xffff_fffe, 0xffff_ffff,
            0x0040_0000 | 0xffff, 0x8000_0000, rng.next() as u32,
        ];
        let seq = rng.pick(&interesting);
        let rand_seq = rng.next() as u32;
        let other_seq = rng.pick(&[0u32, 0xffff, 0xffff_ffff, rand_seq]);
        let version = rng.pick(&[0u32, 1, 2, 2, 3, 0xffff_ffff]);
        let n_inputs = 1 + rng.below(2) as usize;
        let index = rng.below(n_inputs as u64) as usize;
        let cur_script = rng.pick(&[vec![0x51u8], vec![0x52]]);
        let mut inputs = vec![];
        for i in 0..n_inputs {
            if i == index {
                inputs.push(Input { sequence: seq, script: cur_script.clone(), txid: [i as u8 + 1; 32], ..Default::default() });
            } else {
                inputs.push(Input { sequence: other_seq, script: rng.pick(&[vec![0x51u8], vec![0x52]]), txid: [i as u8 + 1; 32], ..Default::default() });
            }
        }
        let n_out = rng.pick(&[0usize, 1, 2, 2, 2, 2, 3, 4]);
        let mut outputs = vec![];
        let mut o0_script = vec![];
        let mut o1_is_fee = false;
        for i in 0..n_out {
            let fee = rng.below(3) == 0;
            let script = if fee { vec![] } else { rng.pick(&[vec![0x51u8], vec![0x52]]) };
            if i == 0 { o0_script = script.clone(); }
            if i == 1 { o1_is_fee = fee; }
            outputs.push(Output { amount: 1 + rng.below(1000), script, ..Default::default() });
        }
        if n_out == 2 && rng.below(2) == 0 {
            // bias towards covenant-satisfying shapes
            outputs[0].script = cur_script.clone();
            outputs[1].script = vec![];
            o0_script = cur_script.clone();
            o1_is_fee = true;
        }
        let tx = Tx { version, locktime: rng.next() as u32, inputs, outputs, index, ..Default::default() };

        let sig_n = rng.below(5);
        let (sig, signer): (&str, Option<u8>) = match sig_n {
            0 => ("@SIG1", Some(1)),
            1 => ("@SIG2", Some(2)),
            2 => ("@SIG3", Some(3)),
            3 => ("@SIG4", Some(4)),
            _ => ("@INVALID", None),
        };
        let branch = rng.below(3);
        let (path, expected) = match branch {
            0 => {
                let disable = (seq >> 31) & 1 == 1;
                let time = (seq >> 22) & 1 == 1;
                let ok = version >= 2 && !disable && !time && (seq & 0xffff) >= delay as u32 && signer == Some(1);
                (heir(sig), ok)
            }
            1 => (cold(sig), signer == Some(2)),
            _ => {
                let cov = n_out == 2 && o0_script == cur_script && o1_is_fee;
                (hot(sig), cov && signer == Some(3))
            }
        };
        let spend = base(delay).witness("PATH", &path).tx(tx.clone());
        let got = spend.run();
        match (expected, got) {
            (true, Ok(())) => {}
            (false, Err(f)) if f.stage == "execution" || f.stage == "satisfaction" => {}
            (e, g) => panic!("round {round} seed {seed}: expected accept={e}, got {g:?}\npath={path} delay={delay} tx={tx:?}"),
        }
    }
}

#[test]
fn fuzz_seed_a() { fuzz(1, 400); }
#[test]
fn fuzz_seed_b() { fuzz(0xdead_beef, 400); }
#[test]
fn fuzz_seed_c() { fuzz(42_424_242, 400); }
