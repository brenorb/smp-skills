mod common;
use common::{Input, Spend, Tx, pubkey};

const SOURCE: &str = include_str!("../simf/contract.simf");

fn coop(a: &str, b: &str, c: &str) -> Spend<'static> {
    Spend::new(SOURCE).witness("PATH", &format!("Left([{a}, {b}, {c}])"))
}

fn recover(sig: &str) -> Spend<'static> {
    Spend::new(SOURCE).witness("PATH", &format!("Right({sig})"))
}

fn seq_tx(version: u32, seqs: &[u32]) -> Tx {
    Tx {
        version,
        inputs: seqs.iter().enumerate().map(|(i, s)| Input { txid: [i as u8 + 1; 32], sequence: *s, ..Default::default() }).collect(),
        ..Default::default()
    }
}

#[test]
fn fixed_keys_match_samples() {
    assert_eq!(pubkey(1), "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
    assert_eq!(pubkey(2), "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5");
    assert_eq!(pubkey(3), "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9");
}

#[test]
fn cooperation_accepts_any_two_in_order() {
    coop("Some(@SIG1)", "Some(@SIG2)", "None").accepts();
    coop("Some(@SIG1)", "None", "Some(@SIG3)").accepts();
    coop("None", "Some(@SIG2)", "Some(@SIG3)").accepts();
}

#[test]
fn cooperation_has_no_time_restriction() {
    // locktime zero, final sequences, version 1: still fine
    let tx = seq_tx(1, &[0xffffffff]);
    coop("Some(@SIG1)", "Some(@SIG2)", "None").tx(tx).accepts();
}

#[test]
fn cooperation_rejects_wrong_count() {
    coop("None", "None", "None").rejects();
    coop("Some(@SIG1)", "None", "None").rejects();
    coop("None", "Some(@SIG2)", "None").rejects();
    coop("None", "None", "Some(@SIG3)").rejects();
    coop("Some(@SIG1)", "Some(@SIG2)", "Some(@SIG3)").rejects();
}

#[test]
fn cooperation_rejects_bad_or_misplaced_signatures() {
    // wrong slot / wrong key
    coop("Some(@SIG2)", "Some(@SIG1)", "None").rejects();
    coop("Some(@SIG1)", "Some(@SIG3)", "None").rejects();
    coop("Some(@SIG4)", "Some(@SIG2)", "None").rejects();
    // invalid signature even though two valid ones are present
    coop("Some(@SIG1)", "Some(@SIG2)", "Some(@INVALID)").rejects();
    coop("Some(@INVALID)", "Some(@SIG2)", "Some(@SIG3)").rejects();
    // invalid in a counted slot
    coop("Some(@INVALID)", "Some(@SIG2)", "None").rejects();
}

#[test]
fn cooperation_signature_covers_transaction() {
    let changed = Tx { locktime: 7, ..Default::default() };
    coop("Some(@SIG1)", "Some(@SIG2)", "None").signed_tx(Tx::default()).tx(Tx { outputs: vec![common::Output { amount: 5, ..Default::default() }, common::Output::fee(94_995)], ..changed }).rejects();
}

#[test]
fn recovery_accepts_at_boundary() {
    recover("@SIG1").tx(seq_tx(2, &[1000])).accepts();
    recover("@SIG1").tx(seq_tx(2, &[1001])).accepts();
    recover("@SIG1").tx(seq_tx(2, &[0xffff])).accepts();
    recover("@SIG1").tx(seq_tx(3, &[1000])).accepts();
}

#[test]
fn recovery_rejects_below_boundary() {
    recover("@SIG1").tx(seq_tx(2, &[999])).rejects();
    recover("@SIG1").tx(seq_tx(2, &[0])).rejects();
    // upper bits ignored: low 16 bits are 0x0000
    recover("@SIG1").tx(seq_tx(2, &[0x10000])).rejects();
}

#[test]
fn recovery_uses_aggregate_not_current_input() {
    // current input (index 0) young, another input old
    recover("@SIG1").tx(seq_tx(2, &[5, 1000])).accepts();
    recover("@SIG1").tx(Tx { index: 1, ..seq_tx(2, &[1000, 5]) }).accepts();
    // none qualify
    recover("@SIG1").tx(seq_tx(2, &[5, 999])).rejects();
}

#[test]
fn recovery_ignores_disabled_and_time_sequences() {
    // bit31 set (disabled) with big low bits: not counted
    recover("@SIG1").tx(seq_tx(2, &[0x8000_0000 | 5000])).rejects();
    // bit22 set (time-based): not counted
    recover("@SIG1").tx(seq_tx(2, &[0x0040_0000 | 5000])).rejects();
    // disabled input does not hide a qualifying one
    recover("@SIG1").tx(seq_tx(2, &[0x8000_0000 | 5000, 1000])).accepts();
    // non-qualifying ones don't satisfy; qualifying other does
    recover("@SIG1").tx(seq_tx(2, &[0x0040_0000 | 5000, 1500])).accepts();
}

#[test]
fn recovery_rejects_version_below_two() {
    recover("@SIG1").tx(seq_tx(1, &[5000])).rejects();
    recover("@SIG1").tx(seq_tx(0, &[5000])).rejects();
}

#[test]
fn recovery_requires_sender_signature() {
    let ok = seq_tx(2, &[2000]);
    recover("@SIG2").tx(ok.clone()).rejects();
    recover("@SIG3").tx(ok.clone()).rejects();
    recover("@INVALID").tx(ok.clone()).rejects();
    // signature must commit to the executing tx
    recover("@SIG1").signed_tx(seq_tx(2, &[2001])).tx(ok).rejects();
}

#[test]
fn escrow_has_no_unilateral_path() {
    coop("None", "None", "Some(@SIG3)").tx(seq_tx(2, &[5000])).rejects();
    recover("@SIG3").tx(seq_tx(2, &[5000])).rejects();
}
