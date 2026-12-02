mod common;
use common::{Input, Spend, Tx, pubkey};

const SOURCE: &str = include_str!("../simf/contract.simf");

fn coop(a: &str, b: &str, c: &str) -> String {
    format!("Left(({a}, {b}, {c}))")
}
fn spend<'a>(w: &str) -> Spend<'a> {
    Spend::new(SOURCE).witness("PATH", w)
}
fn seq_tx(n: u32) -> Tx {
    Tx::sequence(n)
}

#[test]
fn keys_are_a_b_c() {
    assert_eq!(pubkey(1), "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
    assert_eq!(pubkey(2), "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5");
    assert_eq!(pubkey(3), "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9");
}

#[test]
fn cooperation_any_two_in_slot_order() {
    spend(&coop("Some(@SIG1)", "Some(@SIG2)", "None")).accepts();
    spend(&coop("Some(@SIG1)", "None", "Some(@SIG3)")).accepts();
    spend(&coop("None", "Some(@SIG2)", "Some(@SIG3)")).accepts();
}

#[test]
fn cooperation_has_no_time_restriction() {
    let w = coop("Some(@SIG1)", "Some(@SIG2)", "None");
    spend(&w).tx(Tx { locktime: 0, ..Tx::sequence(0xffffffff) }).accepts();
    spend(&w).tx(Tx { version: 1, ..Tx::sequence(0) }).accepts();
    spend(&w).tx(seq_tx(0x80000000)).accepts();
}

#[test]
fn cooperation_wrong_count_rejected() {
    spend(&coop("None", "None", "None")).rejects();
    spend(&coop("Some(@SIG1)", "None", "None")).rejects();
    spend(&coop("None", "Some(@SIG2)", "None")).rejects();
    spend(&coop("None", "None", "Some(@SIG3)")).rejects();
    spend(&coop("Some(@SIG1)", "Some(@SIG2)", "Some(@SIG3)")).rejects();
}

#[test]
fn cooperation_every_supplied_signature_is_verified() {
    spend(&coop("Some(@SIG1)", "Some(@INVALID)", "None")).rejects();
    spend(&coop("Some(@INVALID)", "Some(@SIG2)", "None")).rejects();
    spend(&coop("None", "Some(@SIG2)", "Some(@INVALID)")).rejects();
    // invalid third signature alongside two valid ones
    spend(&coop("Some(@SIG1)", "Some(@SIG2)", "Some(@INVALID)")).rejects();
}

#[test]
fn cooperation_wrong_key_in_slot_rejected() {
    // signatures must match the slot's key
    spend(&coop("Some(@SIG2)", "Some(@SIG1)", "None")).rejects();
    spend(&coop("Some(@SIG4)", "Some(@SIG2)", "None")).rejects();
    spend(&coop("Some(@SIG1)", "None", "Some(@SIG2)")).rejects();
}

#[test]
fn cooperation_signature_covers_transaction() {
    let w = coop("Some(@SIG1)", "Some(@SIG2)", "None");
    let changed = Tx { locktime: 7, ..Tx::sequence(5) };
    spend(&w).signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn recovery_boundary_on_current_input() {
    let w = "Right(@SIG1)";
    spend(w).tx(seq_tx(1000)).accepts();
    spend(w).tx(seq_tx(1001)).accepts();
    spend(w).tx(seq_tx(0xffff)).accepts();
    // default sequence 0xfffffffe has bit31 (disable) set, so it does not count
    spend(w).rejects();
    spend(w).tx(seq_tx(999)).rejects();
    spend(w).tx(seq_tx(0)).rejects();
}

#[test]
fn recovery_ignores_high_bits_other_than_flags() {
    let w = "Right(@SIG1)";
    // bits 16..21 set, low 16 bits 999: still short
    spend(w).tx(seq_tx(0x003f0000 | 999)).rejects();
    spend(w).tx(seq_tx(0x003f0000 | 1000)).accepts();
}

#[test]
fn recovery_disabled_or_time_based_sequences_do_not_count() {
    let w = "Right(@SIG1)";
    spend(w).tx(seq_tx(0x80000000 | 5000)).rejects(); // disable flag
    spend(w).tx(seq_tx(0x00400000 | 5000)).rejects(); // time unit
}

#[test]
fn recovery_requires_version_two() {
    let w = "Right(@SIG1)";
    spend(w).tx(Tx { version: 1, ..Tx::sequence(5000) }).rejects();
    spend(w).tx(Tx { version: 2, ..Tx::sequence(5000) }).accepts();
    spend(w).tx(Tx { version: 3, ..Tx::sequence(5000) }).accepts();
}

#[test]
fn recovery_another_input_may_satisfy_and_current_needs_no_age() {
    let w = "Right(@SIG1)";
    let two = |cur: u32, other: u32| Tx {
        inputs: vec![
            Input { sequence: cur, ..Default::default() },
            Input { txid: [9; 32], sequence: other, ..Default::default() },
        ],
        ..Default::default()
    };
    spend(w).tx(two(0, 1000)).accepts();
    spend(w).tx(two(0x80000000, 1000)).accepts();
    spend(w).tx(two(1000, 0)).accepts();
    spend(w).tx(two(0, 999)).rejects();
    // the other input's disabled sequence does not count; current one is short
    spend(w).tx(two(10, 0x80000000 | 5000)).rejects();
    // maximum across inputs
    spend(w).tx(two(500, 2000)).accepts();
    // current input at index 1
    let idx1 = Tx { index: 1, ..two(1000, 0) };
    spend(w).tx(idx1).accepts();
}

#[test]
fn recovery_needs_valid_sender_signature_only() {
    let t = seq_tx(1000);
    spend("Right(@SIG2)").tx(t.clone()).rejects();
    spend("Right(@SIG3)").tx(t.clone()).rejects();
    spend("Right(@INVALID)").tx(t.clone()).rejects();
    spend("Right(@SIG1)").signed_tx(seq_tx(2000)).tx(t).rejects();
}

#[test]
fn escrow_has_no_unilateral_path() {
    spend("Right(@SIG3)").tx(seq_tx(5000)).rejects();
    spend(&coop("None", "None", "Some(@SIG3)")).rejects();
}
