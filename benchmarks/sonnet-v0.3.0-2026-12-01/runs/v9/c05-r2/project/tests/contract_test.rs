mod common;
use common::{pubkey, Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

const A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const C: &str = "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9";

fn coop(a: &str, b: &str, c: &str) -> Spend<'static> {
    Spend::new(SOURCE).witness("PATH", &format!("Left(({a}, {b}, {c}))"))
}

fn recover(sig: &str) -> Spend<'static> {
    Spend::new(SOURCE).witness("PATH", &format!("Right({sig})"))
}

fn seq_input(sequence: u32, txid: u8) -> Input {
    Input { sequence, txid: [txid; 32], ..Default::default() }
}

#[test]
fn fixed_keys_are_test_secrets_1_2_3() {
    assert_eq!(pubkey(1), A);
    assert_eq!(pubkey(2), B);
    assert_eq!(pubkey(3), C);
}

// ---------- Cooperation ----------

#[test]
fn cooperation_any_two_valid_signatures_accept() {
    coop("Some(@SIG1)", "Some(@SIG2)", "None").accepts();
    coop("Some(@SIG1)", "None", "Some(@SIG3)").accepts();
    coop("None", "Some(@SIG2)", "Some(@SIG3)").accepts();
}

#[test]
fn cooperation_has_no_time_restriction() {
    // Final sequence, version 1, no locktime: still accepted.
    coop("Some(@SIG1)", "Some(@SIG2)", "None").tx(Tx::sequence(0xffffffff)).accepts();
    coop("None", "Some(@SIG2)", "Some(@SIG3)").tx(Tx { version: 1, ..Default::default() }).accepts();
    coop("Some(@SIG1)", "None", "Some(@SIG3)").tx(Tx::sequence(0)).accepts();
}

#[test]
fn cooperation_requires_exactly_two() {
    coop("None", "None", "None").rejects();
    coop("Some(@SIG1)", "None", "None").rejects();
    coop("None", "Some(@SIG2)", "None").rejects();
    coop("None", "None", "Some(@SIG3)").rejects();
    // Three valid signatures is not exactly two.
    coop("Some(@SIG1)", "Some(@SIG2)", "Some(@SIG3)").rejects();
}

#[test]
fn cooperation_verifies_every_supplied_signature() {
    // Invalid signature in an otherwise-sufficient set rejects.
    coop("Some(@SIG1)", "Some(@INVALID)", "None").rejects();
    coop("Some(@INVALID)", "Some(@SIG2)", "None").rejects();
    coop("None", "Some(@SIG2)", "Some(@INVALID)").rejects();
    // Wrong signer in a slot rejects (slot order matters).
    coop("Some(@SIG2)", "Some(@SIG1)", "None").rejects();
    coop("Some(@SIG1)", "Some(@SIG4)", "None").rejects();
    coop("Some(@SIG1)", "None", "Some(@SIG2)").rejects();
}

#[test]
fn cooperation_signatures_cover_transaction() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    coop("Some(@SIG1)", "Some(@SIG2)", "None").signed_tx(Tx::default()).tx(changed).rejects();
    let more = Tx { inputs: vec![Input::default(), seq_input(0xfffffffe, 9)], ..Default::default() };
    coop("Some(@SIG1)", "Some(@SIG2)", "None").signed_tx(Tx::default()).tx(more.clone()).rejects();
    coop("Some(@SIG1)", "Some(@SIG2)", "None").tx(more).accepts();
}

// ---------- Recovery ----------

#[test]
fn recovery_at_boundary_accepts() {
    recover("@SIG1").tx(Tx::sequence(1000)).accepts();
    recover("@SIG1").tx(Tx::sequence(65535)).accepts();
    // Upper bits other than 31/22 are ignored; low 16 bits = 1000.
    recover("@SIG1").tx(Tx::sequence(0x0001_03e8)).accepts();
    recover("@SIG1").tx(Tx { version: 3, ..Tx::sequence(1000) }).accepts();
}

#[test]
fn recovery_below_boundary_rejects() {
    recover("@SIG1").tx(Tx::sequence(999)).rejects();
    recover("@SIG1").tx(Tx::sequence(0)).rejects();
    recover("@SIG1").tx(Tx::default()).rejects(); // 0xfffffffe: bit31 set
    recover("@SIG1").tx(Tx::sequence(0xffffffff)).rejects();
}

#[test]
fn recovery_ignores_disabled_or_time_based_sequences() {
    // bit22 set: time-based, does not count as block distance.
    recover("@SIG1").tx(Tx::sequence(0x0040_03e8)).rejects();
    recover("@SIG1").tx(Tx::sequence(0x0040_ffff)).rejects();
    // bit31 set: disabled.
    recover("@SIG1").tx(Tx::sequence(0x8000_03e8)).rejects();
}

#[test]
fn recovery_requires_version_2() {
    recover("@SIG1").tx(Tx { version: 1, ..Tx::sequence(1000) }).rejects();
    recover("@SIG1").tx(Tx { version: 0, ..Tx::sequence(65535) }).rejects();
}

#[test]
fn recovery_aggregate_can_come_from_another_input() {
    // Current input (index 0) has a final/disabled sequence; another input carries the distance.
    let tx = Tx {
        inputs: vec![seq_input(0xffffffff, 1), seq_input(1000, 2)],
        ..Default::default()
    };
    recover("@SIG1").tx(tx).accepts();
    // Maximum among inputs is taken.
    let tx = Tx {
        inputs: vec![seq_input(5, 1), seq_input(2000, 2), seq_input(0x0040_ffff, 3)],
        ..Default::default()
    };
    recover("@SIG1").tx(tx).accepts();
    // Executing on a different index, current input sequence 0.
    let tx = Tx {
        inputs: vec![seq_input(1000, 1), seq_input(0, 2)],
        index: 1,
        ..Default::default()
    };
    recover("@SIG1").tx(tx).accepts();
    // No qualifying input reaches 1000.
    let tx = Tx {
        inputs: vec![seq_input(999, 1), seq_input(0x0040_03e8, 2), seq_input(0x8000_ffff, 3)],
        ..Default::default()
    };
    recover("@SIG1").tx(tx).rejects();
}

#[test]
fn recovery_requires_sender_signature() {
    recover("@SIG2").tx(Tx::sequence(1000)).rejects();
    recover("@SIG3").tx(Tx::sequence(1000)).rejects();
    recover("@INVALID").tx(Tx::sequence(1000)).rejects();
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Tx::sequence(1000)
    };
    recover("@SIG1").signed_tx(Tx::sequence(1000)).tx(changed).rejects();
}

#[test]
fn escrow_has_no_unilateral_path() {
    coop("None", "None", "Some(@SIG3)").rejects();
    recover("@SIG3").tx(Tx::sequence(65535)).rejects();
    // Escrow signing twice is not possible: slot B checks B's key.
    coop("None", "Some(@SIG3)", "Some(@SIG3)").rejects();
}

#[test]
fn recovery_ignores_absolute_locktime() {
    recover("@SIG1").tx(Tx { locktime: 500_000_123, ..Tx::sequence(1000) }).accepts();
    recover("@SIG1").tx(Tx { locktime: 0, ..Tx::sequence(1000) }).accepts();
}
