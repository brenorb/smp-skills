mod common;
use common::{Input, Output, Spend, Tx, pubkey, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");
const TIMEOUT: u32 = 1000;
const SENDER: usize = 1;
const RECIPIENT: usize = 2;
const PREIMAGE: [u8; 32] = [0x42; 32];

fn hex32(b: &[u8; 32]) -> String {
    format!("0x{}", hex::encode(b))
}

fn base<'a>(sender: usize, recipient: usize, preimage: &[u8; 32], timeout: u32) -> Spend<'a> {
    Spend::new(SOURCE)
        .param("SENDER", &pubkey(sender))
        .param("RECIPIENT", &pubkey(recipient))
        .param("HASH", &hex32(&sha256(preimage)))
        .param("TIMEOUT", &timeout.to_string())
}

fn left(sig: &str) -> String {
    format!("Left({sig})")
}
fn right(pre: &[u8; 32], sig: &str) -> String {
    format!("Right(({}, {sig}))", hex32(pre))
}

fn spend<'a>() -> Spend<'a> {
    base(SENDER, RECIPIENT, &PREIMAGE, TIMEOUT)
}

fn lock_tx(locktime: u32, sequence: u32) -> Tx {
    Tx { locktime, ..Tx::sequence(sequence) }
}

// ---------- directed tests ----------

#[test]
fn recipient_spends_with_preimage_at_any_time() {
    let w = right(&PREIMAGE, "@SIG2");
    spend().witness("PATH", &w).accepts();
    spend().witness("PATH", &w).tx(lock_tx(0, 0xffff_ffff)).accepts();
    spend().witness("PATH", &w).tx(lock_tx(TIMEOUT + 5, 0xffff_fffe)).accepts();
}

#[test]
fn recipient_path_rejections() {
    let mut wrong = PREIMAGE;
    wrong[31] ^= 1;
    spend().witness("PATH", &right(&wrong, "@SIG2")).rejects();
    spend().witness("PATH", &right(&PREIMAGE, "@SIG1")).rejects(); // sender key
    spend().witness("PATH", &right(&PREIMAGE, "@SIG3")).rejects();
    spend().witness("PATH", &right(&PREIMAGE, "@INVALID")).rejects();
    spend().witness("PATH", &right(&wrong, "@SIG1")).rejects();
}

#[test]
fn sender_spends_at_and_after_timeout() {
    let w = left("@SIG1");
    spend().witness("PATH", &w).tx(lock_tx(TIMEOUT, 0xffff_fffe)).accepts();
    spend().witness("PATH", &w).tx(lock_tx(TIMEOUT + 1, 0xffff_fffe)).accepts();
    spend().witness("PATH", &w).tx(lock_tx(499_999_999, 0)).accepts();
}

#[test]
fn sender_cannot_spend_before_timeout() {
    let w = left("@SIG1");
    spend().witness("PATH", &w).rejects(); // locktime 0
    spend().witness("PATH", &w).tx(lock_tx(TIMEOUT - 1, 0xffff_fffe)).rejects();
    spend().witness("PATH", &w).tx(lock_tx(1, 0xffff_fffe)).rejects();
}

#[test]
fn sender_lock_must_be_effective() {
    let w = left("@SIG1");
    // final sequence disables locktime
    spend().witness("PATH", &w).tx(lock_tx(TIMEOUT, 0xffff_ffff)).rejects();
    // time-based locktime is not a height
    spend().witness("PATH", &w).tx(lock_tx(500_000_000, 0xffff_fffe)).rejects();
    spend().witness("PATH", &w).tx(lock_tx(1_700_000_000, 0xffff_fffe)).rejects();
}

#[test]
fn sender_signature_checks() {
    let t = lock_tx(TIMEOUT, 0xffff_fffe);
    spend().witness("PATH", &left("@SIG2")).tx(t.clone()).rejects(); // recipient key
    spend().witness("PATH", &left("@SIG3")).tx(t.clone()).rejects();
    spend().witness("PATH", &left("@INVALID")).tx(t).rejects();
}

#[test]
fn signature_covers_transaction() {
    let t = lock_tx(TIMEOUT, 0xffff_fffe);
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..t.clone()
    };
    spend().witness("PATH", &left("@SIG1")).signed_tx(t.clone()).tx(changed.clone()).rejects();
    let w = right(&PREIMAGE, "@SIG2");
    spend().witness("PATH", &w).signed_tx(Tx::default()).tx(Tx {
        outputs: changed.outputs.clone(),
        ..Tx::default()
    }).rejects();
    // unrequested restrictions: extra input/output and version changes are accepted when signed
    let more = Tx {
        version: 1,
        inputs: vec![Input::default(), Input { txid: [9; 32], sequence: 0xffff_ffff, ..Default::default() }],
        ..t
    };
    spend().witness("PATH", &left("@SIG1")).tx(more).accepts();
}

#[test]
fn timeout_boundaries_other_values() {
    for timeout in [0u32, 1, u32::MAX] {
        let s = || base(SENDER, RECIPIENT, &PREIMAGE, timeout).witness("PATH", &left("@SIG1"));
        if timeout == 0 {
            // effective height 0 >= 0 even when the lock is disabled
            s().tx(lock_tx(0, 0xffff_ffff)).accepts();
            s().tx(lock_tx(1_700_000_000, 0xffff_fffe)).accepts();
        }
        if timeout == u32::MAX {
            s().tx(lock_tx(499_999_999, 0xffff_fffe)).rejects();
        } else if timeout == 0 {
            s().tx(lock_tx(0, 0xffff_fffe)).accepts();
        } else {
            s().tx(lock_tx(timeout - 1, 0xffff_fffe)).rejects();
            s().tx(lock_tx(timeout, 0xffff_fffe)).accepts();
        }
    }
}

// ---------- randomized (fuzz) differential test against the specification ----------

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
}

#[test]
fn fuzz_matches_specification() {
    differential(0x9e37_79b9_7f4a_7c15, 400);
}

/// Run by `simplex test --fuzz`: fresh time-based seed each run (printed for reproduction).
#[simplex::fuzz]
fn fuzz_random_seed(_context: simplex::TestContext<simplex::FuzzMode>) {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64
        | 1;
    println!("fuzz seed = {seed}");
    differential(seed, 1500);
}

fn differential(seed: u64, iterations: usize) {
    let mut rng = Rng(seed);
    let mut counts = [0usize; 2]; // [accepted, rejected]
    for _ in 0..iterations {
        let sender = 1 + rng.below(4) as usize;
        let recipient = 1 + rng.below(4) as usize;
        let timeout = match rng.below(4) {
            0 => rng.below(3) as u32,
            1 => 1000,
            2 => rng.below(2_000) as u32,
            _ => rng.below(600_000_000) as u32,
        };
        let mut preimage = [0u8; 32];
        for b in preimage.iter_mut() {
            *b = rng.below(256) as u8;
        }
        // locktime near timeout, or arbitrary, or time-based
        let locktime = match rng.below(5) {
            0 => timeout,
            1 => timeout.saturating_sub(1),
            2 => timeout.saturating_add(rng.below(3) as u32),
            3 => rng.below(600_000_000) as u32,
            _ => 500_000_000 + rng.below(3) as u32,
        };
        let sequence = match rng.below(3) {
            0 => 0xffff_ffff,
            1 => 0xffff_fffe,
            _ => rng.below(0xffff_fffe) as u32,
        };
        let signer = 1 + rng.below(5) as usize;
        let sig_kind = rng.below(10); // 0 => invalid signature
        let sig = if sig_kind == 0 { "@INVALID".to_string() } else { format!("@SIG{signer}") };
        let sig_valid = sig_kind != 0;

        let is_left = rng.below(2) == 0;
        let mut offered = preimage;
        if !is_left && rng.below(3) == 0 {
            offered[rng.below(32) as usize] ^= 1 << rng.below(8);
        }
        let (witness, expected) = if is_left {
            // a disabled/time-based lock has effective height 0, which still satisfies TIMEOUT = 0
            let effective = if locktime < 500_000_000 && sequence != 0xffff_ffff { locktime } else { 0 };
            let lock_ok = effective >= timeout;
            (left(&sig), lock_ok && sig_valid && signer == sender)
        } else {
            (right(&offered, &sig), offered == preimage && sig_valid && signer == recipient)
        };
        let outputs = vec![
            Output { amount: 1 + rng.below(98_000), ..Default::default() },
            Output::fee(1_000),
        ];
        let tx = Tx { outputs, locktime, ..Tx::sequence(sequence) };
        let s = base(sender, recipient, &preimage, timeout).witness("PATH", &witness).tx(tx);
        let desc = format!(
            "left={is_left} sender={sender} recipient={recipient} signer={signer} sig_valid={sig_valid} \
             timeout={timeout} locktime={locktime} sequence={sequence:#x}"
        );
        let r = s.run();
        match (expected, &r) {
            (true, Ok(())) => counts[0] += 1,
            (false, Err(f)) if f.stage == "execution" => counts[1] += 1,
            _ => panic!("spec says accepted={expected} but got {r:?} for {desc}"),
        }
    }
    println!("fuzz accepted={} rejected={}", counts[0], counts[1]);
    assert!(counts[0] > 20 && counts[1] > 20, "fuzz did not exercise both outcomes");
}
