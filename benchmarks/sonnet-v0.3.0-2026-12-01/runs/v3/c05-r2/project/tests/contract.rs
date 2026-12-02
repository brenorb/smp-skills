mod common;
use common::{Input, Output, Spend, Tx};

const RAW: &str = include_str!("../simf/contract.simf");
const KEY_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const KEY_B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const KEY_C: &str = "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9";

fn source() -> &'static str {
    // A, B, C are exactly test keys 1, 2, 3 (checked in literal_keys_match_request): no swap needed.
    RAW
}

fn spend<'a>() -> Spend<'a> {
    Spend::new(source())
}

fn coop<'a>(a: &str, b: &str, c: &str) -> Spend<'a> {
    spend().witness("PATH", &format!("Left(({a}, {b}, {c}))"))
}

fn recover<'a>(sig: &str) -> Spend<'a> {
    spend().witness("PATH", &format!("Right({sig})"))
}

fn tx_seq(version: u32, sequence: u32) -> Tx {
    Tx { version, ..Tx::sequence(sequence) }
}

#[test]
fn literal_keys_match_request() {
    assert!(RAW.contains(KEY_A) && RAW.contains(KEY_B) && RAW.contains(KEY_C));
    assert_eq!(common::pubkey(1), KEY_A);
    assert_eq!(common::pubkey(2), KEY_B);
    assert_eq!(common::pubkey(3), KEY_C);
}

#[test]
fn coop_all_pairs_accept_without_time_restriction() {
    for tx in [Tx::default(), tx_seq(1, 0xffff_ffff), tx_seq(2, 0), Tx::locktime(0)] {
        coop("Some(@SIG1)", "Some(@SIG2)", "None").tx(tx.clone()).accepts();
        coop("Some(@SIG1)", "None", "Some(@SIG3)").tx(tx.clone()).accepts();
        coop("None", "Some(@SIG2)", "Some(@SIG3)").tx(tx).accepts();
    }
}

#[test]
fn coop_wrong_counts_reject() {
    coop("None", "None", "None").rejects();
    coop("Some(@SIG1)", "None", "None").rejects();
    coop("None", "Some(@SIG2)", "None").rejects();
    coop("None", "None", "Some(@SIG3)").rejects();
    coop("Some(@SIG1)", "Some(@SIG2)", "Some(@SIG3)").rejects();
}

#[test]
fn coop_invalid_or_misplaced_signatures_reject() {
    // invalid present signature, even with two valid ones (third slot)
    coop("Some(@SIG1)", "Some(@SIG2)", "Some(@INVALID)").rejects();
    coop("Some(@SIG1)", "Some(@INVALID)", "Some(@SIG3)").rejects();
    coop("Some(@INVALID)", "Some(@SIG2)", "Some(@SIG3)").rejects();
    coop("Some(@SIG1)", "Some(@INVALID)", "None").rejects();
    // wrong key in a slot
    coop("Some(@SIG2)", "Some(@SIG1)", "None").rejects();
    coop("Some(@SIG1)", "Some(@SIG1)", "None").rejects();
    coop("Some(@SIG4)", "Some(@SIG2)", "None").rejects();
    // slot order matters: C's signature in B's slot
    coop("Some(@SIG1)", "Some(@SIG3)", "None").rejects();
}

#[test]
fn coop_signature_covers_transaction() {
    let changed = Tx { outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)], ..Default::default() };
    coop("Some(@SIG1)", "Some(@SIG2)", "None").signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn recovery_accepts_at_and_above_1000() {
    for seq in [1000u32, 1001, 0xffff, 0x0001_03e8] {
        recover("@SIG1").tx(tx_seq(2, seq)).accepts();
    }
    recover("@SIG1").tx(tx_seq(3, 1000)).accepts();
}

#[test]
fn recovery_rejects_below_or_disabled_or_old() {
    recover("@SIG1").tx(tx_seq(2, 999)).rejects();
    recover("@SIG1").tx(tx_seq(2, 0)).rejects();
    // high bits ignored: low 16 bits are zero
    recover("@SIG1").tx(tx_seq(2, 0x0001_0000)).rejects();
    // disabled (bit 31) and time-based (bit 22) sequences do not qualify
    recover("@SIG1").tx(tx_seq(2, 0x8000_03e8)).rejects();
    recover("@SIG1").tx(tx_seq(2, 0x0040_03e8)).rejects();
    recover("@SIG1").tx(tx_seq(2, 0xffff_fffe)).rejects();
    // version below 2
    recover("@SIG1").tx(tx_seq(1, 1000)).rejects();
    recover("@SIG1").tx(tx_seq(0, 1000)).rejects();
}

#[test]
fn recovery_aggregate_other_input_satisfies() {
    // current input (index 0) is young/final, another input carries the delay
    let other = |seq| Tx {
        inputs: vec![
            Input { sequence: 0xffff_fffe, ..Default::default() },
            Input { sequence: seq, txid: [9; 32], ..Default::default() },
        ],
        ..Default::default()
    };
    recover("@SIG1").tx(other(1000)).accepts();
    recover("@SIG1").tx(other(5000)).accepts();
    recover("@SIG1").tx(other(999)).rejects();
    recover("@SIG1").tx(other(0x8000_03e8)).rejects();
    recover("@SIG1").tx(other(0x0040_03e8)).rejects();
    // current input itself has 1000 but index 1 executes and the other input is also fine
    let swapped = Tx { index: 1, ..other(1000) };
    recover("@SIG1").tx(swapped).accepts();
}

#[test]
fn recovery_requires_sender_signature_only() {
    recover("@SIG2").tx(tx_seq(2, 1000)).rejects();
    recover("@SIG3").tx(tx_seq(2, 1000)).rejects();
    recover("@INVALID").tx(tx_seq(2, 1000)).rejects();
    let changed = Tx { outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)], ..tx_seq(2, 1000) };
    recover("@SIG1").signed_tx(tx_seq(2, 1000)).tx(changed).rejects();
}

#[test]
fn escrow_alone_has_no_path() {
    recover("@SIG3").tx(tx_seq(2, 5000)).rejects();
    coop("None", "None", "Some(@SIG3)").tx(tx_seq(2, 5000)).rejects();
}

#[test]
fn path_is_explicit() {
    // a recovery signature cannot be used in the cooperation branch and vice versa
    coop("Some(@SIG1)", "None", "None").tx(tx_seq(2, 5000)).rejects();
}
