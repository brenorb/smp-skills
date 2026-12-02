mod common;
use common::{Input, Output, Spend, Tx, pubkey};

const SOURCE: &str = include_str!("../simf/contract.simf");

fn coop(w: &str) -> Spend<'_> {
    Spend::new(SOURCE).witness("PATH", w)
}
fn rec(w: &str) -> Spend<'_> {
    Spend::new(SOURCE).witness("PATH", w)
}
fn tx_with(version: u32, seqs: &[u32], index: usize) -> Tx {
    Tx {
        version,
        inputs: seqs
            .iter()
            .enumerate()
            .map(|(i, s)| Input { txid: [i as u8 + 1; 32], sequence: *s, ..Default::default() })
            .collect(),
        index,
        ..Default::default()
    }
}

#[test]
fn keys_are_the_sample_keys() {
    assert_eq!(pubkey(1), "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
    assert_eq!(pubkey(2), "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5");
    assert_eq!(pubkey(3), "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9");
}

#[test]
fn cooperation_two_of_three_accepts() {
    coop("Left((Some(@SIG1), Some(@SIG2), None))").accepts();
    coop("Left((Some(@SIG1), None, Some(@SIG3)))").accepts();
    coop("Left((None, Some(@SIG2), Some(@SIG3)))").accepts();
}

#[test]
fn cooperation_has_no_time_restriction() {
    let w = "Left((Some(@SIG1), Some(@SIG2), None))";
    coop(w).tx(Tx::sequence(0xffffffff)).accepts();
    coop(w).tx(Tx { version: 1, ..Tx::default() }).accepts();
    coop(w).tx(Tx::locktime(5)).accepts();
}

#[test]
fn cooperation_wrong_count_rejects() {
    coop("Left((None, None, None))").rejects();
    coop("Left((Some(@SIG1), None, None))").rejects();
    coop("Left((None, Some(@SIG2), None))").rejects();
    coop("Left((None, None, Some(@SIG3)))").rejects();
    coop("Left((Some(@SIG1), Some(@SIG2), Some(@SIG3)))").rejects();
}

#[test]
fn cooperation_invalid_or_misplaced_signature_rejects() {
    coop("Left((Some(@SIG1), Some(@INVALID), None))").rejects();
    coop("Left((Some(@INVALID), Some(@SIG2), None))").rejects();
    coop("Left((None, Some(@SIG2), Some(@INVALID)))").rejects();
    // invalid extra third signature makes three supplied and also fails verification
    coop("Left((Some(@SIG1), Some(@SIG2), Some(@INVALID)))").rejects();
    // wrong slot order: B's signature in A's slot, etc.
    coop("Left((Some(@SIG2), Some(@SIG1), None))").rejects();
    coop("Left((Some(@SIG3), None, Some(@SIG1)))").rejects();
    // key outside the set
    coop("Left((Some(@SIG4), Some(@SIG2), None))").rejects();
}

#[test]
fn cooperation_signature_covers_transaction() {
    let w = "Left((Some(@SIG1), Some(@SIG2), None))";
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    coop(w).signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn recovery_accepts_at_boundary_on_current_input() {
    rec("Right(@SIG1)").tx(tx_with(2, &[1000], 0)).accepts();
    rec("Right(@SIG1)").tx(tx_with(2, &[1001], 0)).accepts();
    rec("Right(@SIG1)").tx(tx_with(2, &[65535], 0)).accepts();
    // higher bits (not 31 or 22) do not matter beyond the low 16 bits
    rec("Right(@SIG1)").tx(tx_with(2, &[0x0001_03e8], 0)).accepts();
}

#[test]
fn recovery_rejects_below_boundary() {
    rec("Right(@SIG1)").tx(tx_with(2, &[999], 0)).rejects();
    rec("Right(@SIG1)").tx(tx_with(2, &[0], 0)).rejects();
    rec("Right(@SIG1)").tx(Tx::default()).rejects(); // default sequence is disabled
    rec("Right(@SIG1)").tx(tx_with(2, &[0xffffffff], 0)).rejects();
}

#[test]
fn recovery_aggregate_uses_other_input() {
    // current input (index 0) has no age; input 1 carries distance 1000
    rec("Right(@SIG1)").tx(tx_with(2, &[0xfffffffe, 1000], 0)).accepts();
    rec("Right(@SIG1)").tx(tx_with(2, &[0, 1000], 0)).accepts();
    rec("Right(@SIG1)").tx(tx_with(2, &[1000, 0], 1)).accepts();
    // maximum, not sum: two 600s do not combine
    rec("Right(@SIG1)").tx(tx_with(2, &[600, 600], 0)).rejects();
    // other input below the bound
    rec("Right(@SIG1)").tx(tx_with(2, &[0xfffffffe, 999], 0)).rejects();
}

#[test]
fn recovery_ignores_disabled_and_time_based_inputs() {
    // bit31 set: disabled, even with low bits 1000
    rec("Right(@SIG1)").tx(tx_with(2, &[0x8000_03e8], 0)).rejects();
    // bit22 set: time based
    rec("Right(@SIG1)").tx(tx_with(2, &[0x0040_03e8], 0)).rejects();
    rec("Right(@SIG1)").tx(tx_with(2, &[0x0040_03e8, 5], 0)).rejects();
    // a qualifying input still counts alongside disqualified ones
    rec("Right(@SIG1)").tx(tx_with(2, &[0x0040_ffff, 0x8000_ffff, 1000], 0)).accepts();
}

#[test]
fn recovery_requires_version_two() {
    rec("Right(@SIG1)").tx(tx_with(1, &[1000], 0)).rejects();
    rec("Right(@SIG1)").tx(tx_with(0, &[5000], 0)).rejects();
    rec("Right(@SIG1)").tx(tx_with(3, &[1000], 0)).accepts();
}

#[test]
fn recovery_needs_sender_signature() {
    let t = || tx_with(2, &[1000], 0);
    rec("Right(@SIG2)").tx(t()).rejects();
    rec("Right(@SIG3)").tx(t()).rejects();
    rec("Right(@INVALID)").tx(t()).rejects();
}

#[test]
fn recovery_signature_covers_transaction() {
    let t = tx_with(2, &[1000], 0);
    let mut changed = t.clone();
    changed.outputs = vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)];
    rec("Right(@SIG1)").signed_tx(t).tx(changed).rejects();
}

#[test]
fn recovery_is_independent_of_locktime() {
    rec("Right(@SIG1)").tx(Tx { locktime: 7, ..tx_with(2, &[1000], 0) }).accepts();
}
