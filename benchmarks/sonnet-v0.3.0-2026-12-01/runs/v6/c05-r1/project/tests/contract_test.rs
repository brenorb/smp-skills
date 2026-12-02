mod common;
use common::{Input, Output, Spend, Tx, pubkey};

const SOURCE: &str = include_str!("../simf/contract.simf");

fn coop(a: &str, b: &str, c: &str) -> String {
    format!("Left(({a}, {b}, {c}))")
}
fn spend<'a>(w: &str) -> Spend<'a> {
    Spend::new(SOURCE).witness("PATH", w)
}
fn inputs(seqs: &[u32]) -> Tx {
    Tx {
        inputs: seqs.iter().enumerate().map(|(i, s)| Input { txid: [i as u8 + 1; 32], sequence: *s, ..Default::default() }).collect(),
        ..Default::default()
    }
}

#[test]
fn keys_are_a_b_c() {
    assert_eq!(pubkey(1), "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
    assert_eq!(pubkey(2), "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5");
    assert_eq!(pubkey(3), "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9");
}

#[test]
fn cooperation_any_two_accepts() {
    spend(&coop("Some(@SIG1)", "Some(@SIG2)", "None")).accepts();
    spend(&coop("Some(@SIG1)", "None", "Some(@SIG3)")).accepts();
    spend(&coop("None", "Some(@SIG2)", "Some(@SIG3)")).accepts();
    // no time restriction: default tx has sequence 0xfffffffe, locktime 0
    spend(&coop("Some(@SIG1)", "Some(@SIG2)", "None")).tx(Tx::sequence(0xffffffff)).accepts();
}

#[test]
fn cooperation_wrong_count_rejects() {
    spend(&coop("None", "None", "None")).rejects();
    spend(&coop("Some(@SIG1)", "None", "None")).rejects();
    spend(&coop("None", "None", "Some(@SIG3)")).rejects();
    spend(&coop("Some(@SIG1)", "Some(@SIG2)", "Some(@SIG3)")).rejects();
}

#[test]
fn cooperation_bad_signatures_reject() {
    // wrong slot order / wrong key
    spend(&coop("Some(@SIG2)", "Some(@SIG1)", "None")).rejects();
    spend(&coop("Some(@SIG1)", "Some(@SIG3)", "None")).rejects();
    spend(&coop("Some(@SIG1)", "Some(@INVALID)", "None")).rejects();
    spend(&coop("Some(@INVALID)", "None", "Some(@SIG3)")).rejects();
    // invalid extra third signature rejects even with two valid
    spend(&coop("Some(@SIG1)", "Some(@SIG2)", "Some(@INVALID)")).rejects();
    // unrelated key
    spend(&coop("Some(@SIG4)", "Some(@SIG2)", "None")).rejects();
}

#[test]
fn cooperation_signature_covers_transaction() {
    let changed = Tx { outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)], ..Default::default() };
    spend(&coop("Some(@SIG1)", "Some(@SIG2)", "None")).signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn recovery_boundary() {
    let w = "Right(@SIG1)";
    spend(w).tx(Tx::sequence(1000)).accepts();
    spend(w).tx(Tx::sequence(1001)).accepts();
    spend(w).tx(Tx::sequence(0xffff)).accepts();
    spend(w).tx(Tx::sequence(999)).rejects();
    spend(w).tx(Tx::sequence(0)).rejects();
    // only the low 16 bits count
    spend(w).tx(Tx::sequence(0x0001_03e8)).accepts();
    spend(w).tx(Tx::sequence(0x0001_0000)).rejects();
}

#[test]
fn recovery_disabled_or_time_sequences_do_not_count() {
    let w = "Right(@SIG1)";
    spend(w).tx(Tx::sequence(0x8000_03e8)).rejects(); // bit31 disable
    spend(w).tx(Tx::sequence(0x0040_03e8)).rejects(); // bit22 time unit
    spend(w).tx(Tx::sequence(0xffff_ffff)).rejects();
}

#[test]
fn recovery_version() {
    let w = "Right(@SIG1)";
    spend(w).tx(Tx { version: 1, ..Tx::sequence(2000) }).rejects();
    spend(w).tx(Tx { version: 2, ..Tx::sequence(2000) }).accepts();
    spend(w).tx(Tx { version: 3, ..Tx::sequence(2000) }).accepts();
}

#[test]
fn recovery_aggregate_other_input_may_satisfy() {
    let w = "Right(@SIG1)";
    // current input (index 0) young, another old
    spend(w).tx(inputs(&[0, 1000])).accepts();
    spend(w).tx(inputs(&[1, 0x8000_ffff, 5000])).accepts();
    // other inputs do not qualify
    spend(w).tx(inputs(&[1, 0x8000_ffff, 0x0040_ffff])).rejects();
    spend(w).tx(inputs(&[1, 999])).rejects();
    // current old, others young: still passes (max)
    spend(w).tx(inputs(&[1000, 1])).accepts();
    // aggregate is max, not sum
    spend(w).tx(inputs(&[500, 500])).rejects();
}

#[test]
fn recovery_requires_sender_signature_only() {
    let t = Tx::sequence(1000);
    spend("Right(@SIG2)").tx(t.clone()).rejects();
    spend("Right(@SIG3)").tx(t.clone()).rejects();
    spend("Right(@INVALID)").tx(t.clone()).rejects();
    // signature covers the transaction
    let changed = Tx { outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)], ..Tx::sequence(1000) };
    spend("Right(@SIG1)").signed_tx(t).tx(changed).rejects();
}

#[test]
fn escrow_has_no_unilateral_path() {
    let t = Tx::sequence(5000);
    spend(&coop("None", "None", "Some(@SIG3)")).tx(t.clone()).rejects();
    spend("Right(@SIG3)").tx(t).rejects();
}
