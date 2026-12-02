mod common;
use common::{Input, Output, Spend, Tx, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

const LOCK_TIME_THRESHOLD: u32 = 500_000_000;
const FINAL: u32 = 0xffff_ffff;
const NON_FINAL: u32 = 0xffff_fffe;

fn hex32(b: &[u8; 32]) -> String {
    format!("0x{}", hex::encode(b))
}

/// Deterministic xorshift PRNG so failures are reproducible.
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
    fn key(&mut self) -> usize {
        1 + self.below(8) as usize
    }
    fn bytes(&mut self) -> [u8; 32] {
        let mut out = [0u8; 32];
        for c in out.chunks_mut(8) {
            c.copy_from_slice(&self.next().to_be_bytes());
        }
        out
    }
}

struct Case {
    sender: usize,
    recipient: usize,
    preimage: [u8; 32],
    timeout: u32,
}
impl Case {
    fn hash(&self) -> [u8; 32] {
        sha256(&self.preimage)
    }
    fn base(&self) -> Spend<'static> {
        Spend::new(SOURCE)
            .param("SENDER", &format!("@PK{}", self.sender))
            .param("RECIPIENT", &format!("@PK{}", self.recipient))
            .param("HASH", &hex32(&self.hash()))
            .param("TIMEOUT", &self.timeout.to_string())
    }
    fn left(&self, signer: usize) -> Spend<'static> {
        self.base().witness("PATH", &format!("Left(@SIG{signer})"))
    }
    fn right(&self, preimage: &[u8; 32], signer: usize) -> Spend<'static> {
        self.base().witness("PATH", &format!("Right(({}, @SIG{signer}))", hex32(preimage)))
    }
}

fn tx_with(locktime: u32, sequence: u32) -> Tx {
    Tx { locktime, inputs: vec![Input { sequence, ..Default::default() }], ..Default::default() }
}

fn case(rng: &mut Rng) -> Case {
    let timeout = match rng.below(4) {
        0 => 0,
        1 => 1 + rng.below(10) as u32,
        2 => rng.below(1_000_000) as u32,
        _ => LOCK_TIME_THRESHOLD - 1 - rng.below(3) as u32,
    };
    Case { sender: rng.key(), recipient: rng.key(), preimage: rng.bytes(), timeout }
}

fn check(spend: Spend<'static>, expect: bool, what: &str) {
    let r = spend.run();
    assert_eq!(r.is_ok(), expect, "{what}: expected accept={expect}, got {r:?}");
}

// ---- fixed cases ----

#[test]
fn sender_refund_boundary() {
    let c = Case { sender: 1, recipient: 2, preimage: [7; 32], timeout: 1000 };
    c.left(1).tx(tx_with(1000, NON_FINAL)).accepts();
    c.left(1).tx(tx_with(1001, NON_FINAL)).accepts();
    c.left(1).tx(tx_with(499_999_999, NON_FINAL)).accepts();
    c.left(1).tx(tx_with(999, NON_FINAL)).rejects();
    c.left(1).tx(tx_with(0, NON_FINAL)).rejects();
    // time-based locktime is not a height lock
    c.left(1).tx(tx_with(LOCK_TIME_THRESHOLD, NON_FINAL)).rejects();
    c.left(1).tx(tx_with(LOCK_TIME_THRESHOLD + 5000, NON_FINAL)).rejects();
    // final sequence disables the lock
    c.left(1).tx(tx_with(1000, FINAL)).rejects();
}

#[test]
fn sender_refund_zero_timeout() {
    let c = Case { sender: 1, recipient: 2, preimage: [7; 32], timeout: 0 };
    c.left(1).tx(tx_with(0, NON_FINAL)).accepts();
    c.left(1).tx(tx_with(0, FINAL)).accepts();
    c.left(2).tx(tx_with(0, NON_FINAL)).rejects();
}

#[test]
fn sender_refund_needs_sender_signature() {
    let c = Case { sender: 1, recipient: 2, preimage: [7; 32], timeout: 10 };
    let ok = tx_with(10, NON_FINAL);
    c.left(1).tx(ok.clone()).accepts();
    c.left(2).tx(ok.clone()).rejects();
    c.left(3).tx(ok.clone()).rejects();
    c.base().witness("PATH", "Left(@INVALID)").tx(ok).rejects();
}

#[test]
fn recipient_claim_any_time() {
    let c = Case { sender: 1, recipient: 2, preimage: [7; 32], timeout: 1000 };
    for tx in [
        tx_with(0, NON_FINAL),
        tx_with(999, NON_FINAL),
        tx_with(1000, NON_FINAL),
        tx_with(5000, NON_FINAL),
        tx_with(0, FINAL),
        tx_with(LOCK_TIME_THRESHOLD + 1, NON_FINAL),
    ] {
        c.right(&[7; 32], 2).tx(tx).accepts();
    }
}

#[test]
fn recipient_claim_requirements() {
    let c = Case { sender: 1, recipient: 2, preimage: [7; 32], timeout: 1000 };
    // wrong signer (including the sender, even after the timeout)
    c.right(&[7; 32], 1).tx(tx_with(5000, NON_FINAL)).rejects();
    c.right(&[7; 32], 3).rejects();
    c.base().witness("PATH", &format!("Right(({}, @INVALID))", hex32(&[7; 32]))).rejects();
    // wrong preimages
    c.right(&[8; 32], 2).rejects();
    c.right(&[0; 32], 2).rejects();
    let mut flipped = [7u8; 32];
    flipped[31] ^= 1;
    c.right(&flipped, 2).rejects();
    flipped = [7u8; 32];
    flipped[0] ^= 0x80;
    c.right(&flipped, 2).rejects();
    // the hash itself is not the preimage
    c.right(&c.hash(), 2).rejects();
}

#[test]
fn sender_equals_recipient() {
    let c = Case { sender: 3, recipient: 3, preimage: [9; 32], timeout: 50 };
    c.left(3).tx(tx_with(50, NON_FINAL)).accepts();
    c.left(3).tx(tx_with(49, NON_FINAL)).rejects();
    c.right(&[9; 32], 3).accepts();
    c.right(&[1; 32], 3).rejects();
}

#[test]
fn signatures_cover_transaction() {
    let c = Case { sender: 1, recipient: 2, preimage: [7; 32], timeout: 10 };
    let changed = Tx {
        locktime: 10,
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    let base = tx_with(10, NON_FINAL);
    c.left(1).signed_tx(base.clone()).tx(changed.clone()).rejects();
    c.right(&[7; 32], 2).signed_tx(Tx::default()).tx(changed).rejects();
    let more = Tx {
        inputs: vec![Input { sequence: NON_FINAL, ..Default::default() }, Input { txid: [9; 32], ..Default::default() }],
        locktime: 10,
        ..Default::default()
    };
    c.left(1).signed_tx(base).tx(more.clone()).rejects();
    // unrequested restrictions: extra inputs/outputs/versions are fine when signed
    c.left(1).tx(more.clone()).accepts();
    c.right(&[7; 32], 2).tx(more).accepts();
    for version in [1, 2, 3] {
        c.left(1).tx(Tx { version, ..tx_with(10, NON_FINAL) }).accepts();
        c.right(&[7; 32], 2).tx(Tx { version, ..Default::default() }).accepts();
    }
}

#[test]
fn other_input_sequence_unlocks_height() {
    // the effective lock height uses the transaction locktime; one non-final input suffices
    let c = Case { sender: 1, recipient: 2, preimage: [7; 32], timeout: 10 };
    let tx = Tx {
        locktime: 10,
        inputs: vec![Input { sequence: FINAL, ..Default::default() }, Input { txid: [9; 32], sequence: NON_FINAL, ..Default::default() }],
        ..Default::default()
    };
    let r = c.left(1).tx(tx).run();
    assert!(r.is_ok(), "{r:?}");
}

#[test]
fn malformed_witness_is_not_a_rejection() {
    let c = Case { sender: 1, recipient: 2, preimage: [7; 32], timeout: 10 };
    // wrong-shaped witness must be reported as a harness failure, not a program rejection
    assert!(c.base().witness("PATH", "Left(0x00)").run().is_err());
}

// ---- randomized (fuzz) tests ----

#[test]
fn fuzz_left_branch() {
    let mut rng = Rng(0x9e3779b97f4a7c15);
    for i in 0..150 {
        let c = case(&mut rng);
        let signer = if rng.below(3) == 0 { c.sender } else { rng.key() };
        // locktime around the timeout boundary, or time-based
        let locktime = match rng.below(6) {
            0 => c.timeout,
            1 => c.timeout.saturating_sub(1),
            2 => c.timeout.saturating_add(1 + rng.below(1000) as u32).min(LOCK_TIME_THRESHOLD - 1),
            3 => rng.below(LOCK_TIME_THRESHOLD as u64) as u32,
            4 => LOCK_TIME_THRESHOLD + rng.below(1_000_000) as u32,
            _ => c.timeout,
        };
        let sequence = if rng.below(4) == 0 { FINAL } else { NON_FINAL - rng.below(3) as u32 };
        let effective = if locktime >= LOCK_TIME_THRESHOLD || sequence == FINAL { 0 } else { locktime };
        let expect = signer == c.sender && effective >= c.timeout;
        check(
            c.left(signer).tx(tx_with(locktime, sequence)),
            expect,
            &format!("left #{i} sender={} signer={signer} T={} lt={locktime} seq={sequence:#x}", c.sender, c.timeout),
        );
    }
}

#[test]
fn fuzz_right_branch() {
    let mut rng = Rng(0xdeadbeefcafef00d);
    for i in 0..150 {
        let c = case(&mut rng);
        let signer = if rng.below(3) == 0 { c.recipient } else { rng.key() };
        let preimage = match rng.below(4) {
            0 => rng.bytes(),
            1 => {
                let mut p = c.preimage;
                p[rng.below(32) as usize] ^= 1 << rng.below(8);
                p
            }
            _ => c.preimage,
        };
        let locktime = if rng.below(2) == 0 { 0 } else { rng.below(2_000_000_000) as u32 };
        let sequence = if rng.below(3) == 0 { FINAL } else { NON_FINAL };
        let expect = signer == c.recipient && preimage == c.preimage;
        check(
            c.right(&preimage, signer).tx(tx_with(locktime, sequence)),
            expect,
            &format!("right #{i} recipient={} signer={signer} lt={locktime}", c.recipient),
        );
    }
}

#[test]
fn fuzz_signature_binding() {
    let mut rng = Rng(0x1234_5678_9abc_def1);
    for i in 0..40 {
        let c = case(&mut rng);
        let lt = c.timeout.min(LOCK_TIME_THRESHOLD - 1);
        let signed = tx_with(lt, NON_FINAL);
        let amount = 1 + rng.below(90_000);
        let changed = Tx {
            outputs: vec![Output { amount, ..Default::default() }, Output::fee(99_000 - amount)],
            ..signed.clone()
        };
        let left = rng.below(2) == 0;
        let spend = if left { c.left(c.sender) } else { c.right(&c.preimage, c.recipient) };
        check(spend.signed_tx(signed).tx(changed), false, &format!("binding #{i}"));
    }
}
