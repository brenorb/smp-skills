mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Test secrets: @PK1 = A, @PK2 = B, @PK3 = C (x-only generator multiples 1, 2, 3).
// @SIGn signs sig_all_hash with secret n; @INVALID is 64 zero bytes.

/// Cooperation base: A and B sign, C absent.
fn coop<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("PATH", "Left((Some(@SIG1), Some(@SIG2), None))")
}

/// Recovery base: sender A signs.
fn recovery<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("PATH", "Right(@SIG1)")
}

/// Transaction whose only input has this sequence (version 2).
fn seq(sequence: u32) -> Tx {
    Tx::sequence(sequence)
}

/// Transaction with the given input sequences; the executing input is index 0.
fn seqs(sequences: &[u32]) -> Tx {
    Tx {
        inputs: sequences.iter().map(|&s| Input { sequence: s, ..Default::default() }).collect(),
        ..Default::default()
    }
}

// ---------- Cooperation: acceptance ----------

#[test]
fn coop_ab_accepts() {
    coop().accepts();
    coop().tx(Tx::default()).accepts();
}

#[test]
fn coop_ac_accepts() {
    Spend::new(SOURCE).witness("PATH", "Left((Some(@SIG1), None, Some(@SIG3)))").accepts();
}

#[test]
fn coop_bc_accepts() {
    Spend::new(SOURCE).witness("PATH", "Left((None, Some(@SIG2), Some(@SIG3)))").accepts();
}

#[test]
fn coop_has_no_time_restriction() {
    coop().tx(Tx { version: 1, locktime: 500, ..Tx::sequence(0) }).accepts();
    coop().tx(Tx { locktime: 1_000_000_000, ..Tx::sequence(0xffff_fffe) }).accepts();
    coop().tx(Tx::sequence(0)).accepts();
}

#[test]
fn coop_unrequested_fields_may_change() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    coop().tx(changed).accepts();
}

// ---------- Cooperation: rejection ----------

#[test]
fn coop_one_signature_rejects() {
    Spend::new(SOURCE).witness("PATH", "Left((Some(@SIG1), None, None))").rejects();
    Spend::new(SOURCE).witness("PATH", "Left((None, Some(@SIG2), None))").rejects();
    Spend::new(SOURCE).witness("PATH", "Left((None, None, Some(@SIG3)))").rejects();
}

#[test]
fn coop_no_signature_rejects() {
    Spend::new(SOURCE).witness("PATH", "Left((None, None, None))").rejects();
}

#[test]
fn coop_three_signatures_reject() {
    Spend::new(SOURCE).witness("PATH", "Left((Some(@SIG1), Some(@SIG2), Some(@SIG3)))").rejects();
}

#[test]
fn coop_invalid_extra_signature_rejects() {
    Spend::new(SOURCE).witness("PATH", "Left((Some(@SIG1), Some(@SIG2), Some(@INVALID)))").rejects();
}

#[test]
fn coop_invalid_present_signature_rejects_even_with_two_valid() {
    Spend::new(SOURCE).witness("PATH", "Left((Some(@INVALID), Some(@SIG2), Some(@SIG3)))").rejects();
    Spend::new(SOURCE).witness("PATH", "Left((Some(@SIG1), Some(@INVALID), Some(@SIG3)))").rejects();
}

#[test]
fn coop_signature_in_wrong_slot_rejects() {
    Spend::new(SOURCE).witness("PATH", "Left((Some(@SIG2), Some(@SIG1), None))").rejects();
    Spend::new(SOURCE).witness("PATH", "Left((Some(@SIG1), None, Some(@SIG1)))").rejects();
}

#[test]
fn coop_escrow_key_alone_rejects() {
    Spend::new(SOURCE).witness("PATH", "Left((None, None, Some(@SIG3)))").rejects();
}

#[test]
fn coop_signature_covers_outputs() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    coop().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn coop_signature_covers_locktime() {
    coop().signed_tx(Tx::default()).tx(Tx::locktime(5)).rejects();
}

// ---------- Recovery: acceptance ----------

#[test]
fn recovery_accepts_at_and_above_1000() {
    recovery().tx(seq(1000)).accepts();
    recovery().tx(seq(2000)).accepts();
    recovery().tx(seq(0xffff)).accepts();
}

#[test]
fn recovery_accepts_other_input_with_delay() {
    recovery().tx(seqs(&[0, 1000])).accepts();
}

#[test]
fn recovery_current_input_age_not_checked() {
    // The executing input (index 1) has sequence 0; input 0 supplies the delay.
    let tx = Tx { index: 1, ..seqs(&[1000, 0]) };
    recovery().tx(tx).accepts();
}

#[test]
fn recovery_aggregate_is_maximum_over_inputs() {
    recovery().tx(seqs(&[500, 1200])).accepts();
    recovery().tx(seqs(&[500, 900])).rejects();
}

#[test]
fn recovery_low_16_bits_are_the_distance() {
    // 0x0001_0000 | 1000: bit 16 is outside the 16-bit distance.
    recovery().tx(seq(0x0001_0000 | 1000)).accepts();
    // 0x0001_0000 | 999: distance is 999.
    recovery().tx(seq(0x0001_0000 | 999)).rejects();
}

#[test]
fn recovery_changed_outputs_resigned_accepts() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Tx::sequence(1000)
    };
    recovery().tx(changed).accepts();
}

// ---------- Recovery: rejection ----------

#[test]
fn recovery_below_1000_rejects() {
    recovery().tx(seq(999)).rejects();
    recovery().tx(seq(0)).rejects();
}

#[test]
fn recovery_version_below_2_rejects() {
    recovery().tx(Tx { version: 1, ..Tx::sequence(1000) }).rejects();
}

#[test]
fn recovery_time_based_sequence_rejects() {
    // bit22 set: time-based lock, which contributes no block distance.
    recovery().tx(seq(0x0040_0000 | 1000)).rejects();
    recovery().tx(seqs(&[0, 0x0040_0000 | 5000])).rejects();
}

#[test]
fn recovery_disabled_sequence_rejects() {
    // bit31 set: disabled, contributes no distance.
    recovery().tx(seq(0x8000_0000 | 1000)).rejects();
    recovery().tx(seqs(&[0, 0x8000_0000 | 5000])).rejects();
}

#[test]
fn recovery_wrong_key_rejects() {
    Spend::new(SOURCE).witness("PATH", "Right(@SIG2)").tx(seq(1000)).rejects();
    Spend::new(SOURCE).witness("PATH", "Right(@SIG3)").tx(seq(1000)).rejects();
    Spend::new(SOURCE).witness("PATH", "Right(@INVALID)").tx(seq(1000)).rejects();
}

#[test]
fn recovery_signature_covers_sequence() {
    recovery().signed_tx(Tx { version: 2, ..Tx::sequence(0) }).tx(seq(1000)).rejects();
}
