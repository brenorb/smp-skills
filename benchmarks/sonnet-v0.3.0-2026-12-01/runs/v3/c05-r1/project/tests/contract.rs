mod common;
use common::{Input, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

fn coop(a: &str, b: &str, c: &str) -> String {
    format!("Left([{a}, {b}, {c}])")
}
fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
}
fn seq_tx(version: u32, sequences: &[u32], index: usize) -> Tx {
    Tx {
        version,
        inputs: sequences.iter().enumerate().map(|(i, s)| Input { sequence: *s, txid: [i as u8; 32], ..Default::default() }).collect(),
        index,
        ..Default::default()
    }
}
fn recover<'a>(tx: Tx) -> Spend<'a> {
    spend().witness("PATH", "Right(@SIG1)").tx(tx)
}

#[test]
fn keys_match_test_keys() {
    assert!(SOURCE.contains(&common::pubkey(1)[2..]));
    assert!(SOURCE.contains(&common::pubkey(2)[2..]));
    assert!(SOURCE.contains(&common::pubkey(3)[2..]));
}

#[test]
fn cooperation_every_pair_accepts() {
    spend().witness("PATH", &coop("Some(@SIG1)", "Some(@SIG2)", "None")).accepts();
    spend().witness("PATH", &coop("Some(@SIG1)", "None", "Some(@SIG3)")).accepts();
    spend().witness("PATH", &coop("None", "Some(@SIG2)", "Some(@SIG3)")).accepts();
}

#[test]
fn cooperation_wrong_counts_reject() {
    spend().witness("PATH", &coop("None", "None", "None")).rejects();
    spend().witness("PATH", &coop("Some(@SIG1)", "None", "None")).rejects();
    spend().witness("PATH", &coop("None", "Some(@SIG2)", "None")).rejects();
    spend().witness("PATH", &coop("None", "None", "Some(@SIG3)")).rejects();
    spend().witness("PATH", &coop("Some(@SIG1)", "Some(@SIG2)", "Some(@SIG3)")).rejects();
}

#[test]
fn cooperation_invalid_or_misplaced_signatures_reject() {
    // invalid extra signature alongside two valid ones
    spend().witness("PATH", &coop("Some(@SIG1)", "Some(@SIG2)", "Some(@INVALID)")).rejects();
    spend().witness("PATH", &coop("Some(@INVALID)", "Some(@SIG2)", "Some(@SIG3)")).rejects();
    // invalid in a counted slot
    spend().witness("PATH", &coop("Some(@SIG1)", "Some(@INVALID)", "None")).rejects();
    // wrong key in slot
    spend().witness("PATH", &coop("Some(@SIG2)", "Some(@SIG1)", "None")).rejects();
    spend().witness("PATH", &coop("Some(@SIG1)", "Some(@SIG1)", "None")).rejects();
    spend().witness("PATH", &coop("Some(@SIG1)", "None", "Some(@SIG2)")).rejects();
}

#[test]
fn cooperation_has_no_time_restriction_and_ignores_unrequested_fields() {
    let w = coop("Some(@SIG2)", "Some(@SIG3)", "None");
    let _ = w;
    let w = coop("None", "Some(@SIG2)", "Some(@SIG3)");
    spend().witness("PATH", &w).tx(seq_tx(1, &[0xffff_ffff], 0)).accepts();
    spend().witness("PATH", &w).tx(seq_tx(2, &[0x8000_0000], 0)).accepts();
    spend().witness("PATH", &w).tx(Tx { locktime: 7, ..seq_tx(2, &[5, 9], 0) }).accepts();
}

#[test]
fn cooperation_signature_commits_to_transaction() {
    let changed = Tx { version: 3, ..Default::default() };
    spend().witness("PATH", &coop("Some(@SIG1)", "Some(@SIG2)", "None")).signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn recovery_boundary() {
    recover(seq_tx(2, &[1000], 0)).accepts();
    recover(seq_tx(2, &[1001], 0)).accepts();
    recover(seq_tx(2, &[65535], 0)).accepts();
    recover(seq_tx(2, &[999], 0)).rejects();
    recover(seq_tx(2, &[0], 0)).rejects();
}

#[test]
fn recovery_requires_version_2_and_enabled_block_sequence() {
    recover(seq_tx(1, &[1000], 0)).rejects();
    recover(seq_tx(0, &[1000], 0)).rejects();
    recover(seq_tx(3, &[1000], 0)).accepts();
    // disabled (bit31) and time-based (bit22) sequences do not count
    recover(seq_tx(2, &[0x8000_0000 | 1000], 0)).rejects();
    recover(seq_tx(2, &[0x0040_0000 | 1000], 0)).rejects();
    // only low 16 bits are the distance
    recover(seq_tx(2, &[0x0001_0000 | 5], 0)).rejects();
    recover(seq_tx(2, &[0x0001_0000 | 1000], 0)).accepts();
}

#[test]
fn recovery_uses_aggregate_distance_from_any_input() {
    // current input has no age; another input satisfies the check
    recover(seq_tx(2, &[0, 1000], 0)).accepts();
    recover(seq_tx(2, &[1000, 0], 1)).accepts();
    // other input disabled/time-based does not satisfy
    recover(seq_tx(2, &[0, 0x8000_0000 | 1000], 0)).rejects();
    recover(seq_tx(2, &[0, 0x0040_0000 | 1000], 0)).rejects();
    // current input disabled but another qualifies
    recover(seq_tx(2, &[0xffff_ffff, 1000], 0)).accepts();
    // max not sum
    recover(seq_tx(2, &[500, 500], 0)).rejects();
}

#[test]
fn recovery_needs_sender_signature_only() {
    let tx = seq_tx(2, &[1000], 0);
    for w in ["Right(@SIG2)", "Right(@SIG3)", "Right(@INVALID)"] {
        spend().witness("PATH", w).tx(tx.clone()).rejects();
    }
}

#[test]
fn escrow_has_no_unilateral_path() {
    let tx = seq_tx(2, &[1000], 0);
    spend().witness("PATH", &coop("None", "None", "Some(@SIG3)")).tx(tx.clone()).rejects();
    spend().witness("PATH", "Right(@SIG3)").tx(tx).rejects();
}

#[test]
fn recovery_signature_commits_to_transaction() {
    let base = seq_tx(2, &[1000], 0);
    let changed = Tx { locktime: 3, ..base.clone() };
    spend().witness("PATH", "Right(@SIG1)").signed_tx(base).tx(changed).rejects();
}
