mod common;
use common::{pubkey, Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

const A: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const B: &str = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const C: &str = "f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9";

fn coop<'a>(a: &str, b: &str, c: &str) -> Spend<'a> {
    Spend::new(SOURCE).witness("PATH", &format!("Left(({a}, {b}, {c}))"))
}

fn recover<'a>(sig: &str) -> Spend<'a> {
    Spend::new(SOURCE).witness("PATH", &format!("Right({sig})"))
}

fn two_inputs(seq0: u32, seq1: u32, version: u32) -> Tx {
    Tx {
        version,
        inputs: vec![
            Input { sequence: seq0, ..Default::default() },
            Input { txid: [9; 32], sequence: seq1, ..Default::default() },
        ],
        ..Default::default()
    }
}

#[test]
fn fixture_keys_are_the_requested_keys() {
    assert!(pubkey(1).to_lowercase().ends_with(A));
    assert!(pubkey(2).to_lowercase().ends_with(B));
    assert!(pubkey(3).to_lowercase().ends_with(C));
}

// ---------- cooperation ----------

#[test]
fn cooperation_any_two_of_three() {
    coop("Some(@SIG1)", "Some(@SIG2)", "None").accepts();
    coop("Some(@SIG1)", "None", "Some(@SIG3)").accepts();
    coop("None", "Some(@SIG2)", "Some(@SIG3)").accepts();
}

#[test]
fn cooperation_has_no_time_restriction() {
    // version 1, final sequence, locktime 0: no relative/absolute lock at all
    let tx = Tx { version: 1, ..Tx::sequence(0xffffffff) };
    coop("Some(@SIG1)", "Some(@SIG2)", "None").tx(tx).accepts();
    coop("None", "Some(@SIG2)", "Some(@SIG3)").tx(Tx::sequence(0)).accepts();
}

#[test]
fn cooperation_requires_exactly_two() {
    coop("None", "None", "None").rejects();
    coop("Some(@SIG1)", "None", "None").rejects();
    coop("None", "Some(@SIG2)", "None").rejects();
    coop("None", "None", "Some(@SIG3)").rejects();
    coop("Some(@SIG1)", "Some(@SIG2)", "Some(@SIG3)").rejects();
}

#[test]
fn cooperation_verifies_every_supplied_signature() {
    coop("Some(@SIG1)", "Some(@SIG2)", "Some(@INVALID)").rejects();
    coop("Some(@INVALID)", "Some(@SIG2)", "Some(@SIG3)").rejects();
    coop("Some(@SIG1)", "Some(@INVALID)", "None").rejects();
}

#[test]
fn cooperation_slots_are_ordered() {
    coop("Some(@SIG2)", "Some(@SIG1)", "None").rejects();
    coop("Some(@SIG3)", "None", "Some(@SIG1)").rejects();
    coop("Some(@SIG1)", "Some(@SIG4)", "None").rejects();
    coop("Some(@SIG1)", "Some(@SIG1)", "None").rejects();
}

#[test]
fn cooperation_signatures_cover_the_transaction() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    coop("Some(@SIG1)", "Some(@SIG2)", "None").signed_tx(Tx::default()).tx(changed).rejects();
}

// ---------- recovery ----------

#[test]
fn recovery_at_exact_boundary() {
    recover("@SIG1").tx(Tx::sequence(1000)).accepts();
    recover("@SIG1").tx(Tx::sequence(0xffff)).accepts();
    recover("@SIG1").tx(Tx::sequence(999)).rejects();
    recover("@SIG1").tx(Tx::sequence(0)).rejects();
    recover("@SIG1").tx(Tx::default()).rejects();
}

#[test]
fn recovery_uses_low_16_bits_only() {
    // bits other than 31 and 22 are ignored; distance is the low 16 bits
    recover("@SIG1").tx(Tx::sequence(0x0001_03e8)).accepts();
    recover("@SIG1").tx(Tx::sequence(0x0001_03e7)).rejects();
}

#[test]
fn recovery_requires_version_2() {
    recover("@SIG1").tx(Tx { version: 1, ..Tx::sequence(1000) }).rejects();
    recover("@SIG1").tx(Tx { version: 3, ..Tx::sequence(1000) }).accepts();
}

#[test]
fn recovery_ignores_disabled_or_time_sequences() {
    recover("@SIG1").tx(Tx::sequence(0x8000_0000 | 1000)).rejects();
    recover("@SIG1").tx(Tx::sequence(0x0040_0000 | 1000)).rejects();
}

#[test]
fn recovery_aggregate_may_come_from_another_input() {
    // current input (index 0) has no relative lock; another input carries 1000
    recover("@SIG1").tx(two_inputs(0xffff_fffe, 1000, 2)).accepts();
    recover("@SIG1").tx(two_inputs(0xffff_ffff, 2000, 2)).accepts();
    // current input carries it, another does not
    recover("@SIG1").tx(two_inputs(1000, 0xffff_ffff, 2)).accepts();
    // maximum over inputs
    recover("@SIG1").tx(two_inputs(5, 999, 2)).rejects();
    recover("@SIG1").tx(two_inputs(0x0040_0000 | 5000, 999, 2)).rejects();
    // executing at index 1 too
    recover("@SIG1").tx(Tx { index: 1, ..two_inputs(1000, 0xffff_fffe, 2) }).accepts();
}

#[test]
fn recovery_requires_sender_signature() {
    recover("@SIG2").tx(Tx::sequence(1000)).rejects();
    recover("@SIG3").tx(Tx::sequence(1000)).rejects();
    recover("@INVALID").tx(Tx::sequence(1000)).rejects();
}

#[test]
fn recovery_signature_covers_the_transaction() {
    recover("@SIG1").signed_tx(Tx::sequence(1000)).tx(Tx::sequence(1001)).rejects();
}

// ---------- escrow has no unilateral path ----------

#[test]
fn escrow_alone_cannot_spend() {
    coop("None", "None", "Some(@SIG3)").tx(Tx::sequence(5000)).rejects();
    recover("@SIG3").tx(Tx::sequence(5000)).rejects();
}
