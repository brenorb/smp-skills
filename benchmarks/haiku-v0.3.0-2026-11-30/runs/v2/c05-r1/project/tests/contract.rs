mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Test secrets: @PK1 = A (generator), @PK2 = B (2G), @PK3 = C (3G).
// @SIG4 and @SIG5 are keys that are not part of the escrow.

fn path(witness: &'static str) -> Spend<'static> {
    Spend::new(SOURCE).witness("SPEND_PATH", witness)
}

fn tx_with(version: u32, sequence: u32) -> Tx {
    Tx { version, ..Tx::sequence(sequence) }
}

// ---------- Cooperation path: exactly two of (A, B, C), in slot order ----------

#[test]
fn cooperate_accepts_every_two_of_three() {
    path("Left((Some(@SIG1), Some(@SIG2), None))").accepts();
    path("Left((Some(@SIG1), None, Some(@SIG3)))").accepts();
    path("Left((None, Some(@SIG2), Some(@SIG3)))").accepts();
}

#[test]
fn cooperate_rejects_three_signatures() {
    path("Left((Some(@SIG1), Some(@SIG2), Some(@SIG3)))").rejects();
}

#[test]
fn cooperate_rejects_fewer_than_two_signatures() {
    path("Left((None, None, None))").rejects();
    path("Left((Some(@SIG1), None, None))").rejects();
    path("Left((None, Some(@SIG2), None))").rejects();
    path("Left((None, None, Some(@SIG3)))").rejects();
}

#[test]
fn cooperate_rejects_invalid_present_signature() {
    // An invalid signature in any present slot rejects, even with two valid ones.
    path("Left((Some(@SIG1), Some(@SIG2), Some(@INVALID)))").rejects();
    path("Left((Some(@INVALID), Some(@SIG2), Some(@SIG3)))").rejects();
    path("Left((Some(@SIG1), Some(@INVALID), None))").rejects();
    path("Left((Some(@SIG1), Some(@INVALID), Some(@SIG3)))").rejects();
}

#[test]
fn cooperate_rejects_signatures_from_other_keys() {
    path("Left((Some(@SIG4), Some(@SIG2), None))").rejects();
    path("Left((Some(@SIG1), Some(@SIG5), None))").rejects();
    path("Left((Some(@SIG1), Some(@SIG2), Some(@SIG4)))").rejects();
}

#[test]
fn cooperate_checks_slot_order() {
    // B's signature in slot A and A's signature in slot B: wrong key per slot.
    path("Left((Some(@SIG2), Some(@SIG1), None))").rejects();
    path("Left((Some(@SIG3), None, Some(@SIG1)))").rejects();
}

#[test]
fn cooperate_has_no_time_restriction() {
    path("Left((Some(@SIG1), Some(@SIG2), None))")
        .tx(Tx { version: 1, ..Tx::sequence(0xffff_ffff) })
        .accepts();
    path("Left((Some(@SIG1), Some(@SIG2), None))")
        .tx(Tx { version: 2, locktime: 1_700_000_000, ..Tx::sequence(0) })
        .accepts();
}

#[test]
fn cooperate_does_not_restrict_outputs() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    path("Left((Some(@SIG1), Some(@SIG2), None))").tx(changed).accepts();
}

#[test]
fn cooperate_signature_covers_outputs() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    path("Left((Some(@SIG1), Some(@SIG2), None))")
        .signed_tx(Tx::default())
        .tx(changed)
        .rejects();
}

#[test]
fn cooperate_signature_covers_every_input() {
    let more = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    path("Left((Some(@SIG1), Some(@SIG2), None))")
        .signed_tx(Tx::default())
        .tx(more)
        .rejects();
}

// ---------- Escrow key has no unilateral path ----------

#[test]
fn escrow_key_alone_cannot_spend() {
    path("Left((None, None, Some(@SIG3)))").rejects();
    path("Right(@SIG3)").tx(tx_with(2, 1000)).rejects();
}

// ---------- Recovery path: sender signature and aggregate distance >= 1000 ----------

#[test]
fn recovery_accepts_at_and_above_minimum_distance() {
    path("Right(@SIG1)").tx(tx_with(2, 1000)).accepts();
    path("Right(@SIG1)").tx(tx_with(2, 1001)).accepts();
    path("Right(@SIG1)").tx(tx_with(2, 65535)).accepts();
}

#[test]
fn recovery_rejects_below_minimum_distance() {
    path("Right(@SIG1)").tx(tx_with(2, 999)).rejects();
    path("Right(@SIG1)").tx(tx_with(2, 1)).rejects();
    path("Right(@SIG1)").tx(tx_with(2, 0)).rejects();
}

#[test]
fn recovery_rejects_final_sequence() {
    path("Right(@SIG1)").tx(tx_with(2, 0xffff_ffff)).rejects();
}

#[test]
fn recovery_rejects_version_below_two() {
    path("Right(@SIG1)").tx(tx_with(1, 1000)).rejects();
    path("Right(@SIG1)").tx(tx_with(1, 65535)).rejects();
}

#[test]
fn recovery_rejects_time_based_sequence() {
    // bit 22 set: 512-second units, not blocks.
    path("Right(@SIG1)").tx(tx_with(2, 0x0040_03e8)).rejects();
}

#[test]
fn recovery_rejects_disabled_sequence() {
    // bit 31 set: relative lock disabled.
    path("Right(@SIG1)").tx(tx_with(2, 0x8000_03e8)).rejects();
}

#[test]
fn recovery_uses_low_16_bits_of_sequence() {
    // Bit 16 is outside the low 16 bits; the distance is still 1000.
    path("Right(@SIG1)").tx(tx_with(2, 0x0001_03e8)).accepts();
}

#[test]
fn recovery_accepts_distance_from_another_input() {
    let other = Tx {
        version: 2,
        inputs: vec![
            Input { sequence: 0xffff_ffff, ..Default::default() },
            Input { txid: [9; 32], sequence: 1000, ..Default::default() },
        ],
        index: 0,
        ..Default::default()
    };
    path("Right(@SIG1)").tx(other).accepts();
}

#[test]
fn recovery_rejects_when_no_input_qualifies() {
    let base = |other_sequence: u32| Tx {
        version: 2,
        inputs: vec![
            Input { sequence: 0xffff_ffff, ..Default::default() },
            Input { txid: [9; 32], sequence: other_sequence, ..Default::default() },
        ],
        index: 0,
        ..Default::default()
    };
    path("Right(@SIG1)").tx(base(999)).rejects();
    path("Right(@SIG1)").tx(base(0x0040_03e8)).rejects();
    path("Right(@SIG1)").tx(base(0x8000_03e8)).rejects();
}

#[test]
fn recovery_requires_sender_signature() {
    path("Right(@SIG2)").tx(tx_with(2, 1000)).rejects();
    path("Right(@SIG3)").tx(tx_with(2, 1000)).rejects();
    path("Right(@SIG4)").tx(tx_with(2, 1000)).rejects();
    path("Right(@INVALID)").tx(tx_with(2, 1000)).rejects();
}

#[test]
fn recovery_does_not_restrict_outputs() {
    let changed = Tx {
        version: 2,
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Tx::sequence(1000)
    };
    path("Right(@SIG1)").tx(changed).accepts();
}

#[test]
fn recovery_signature_covers_outputs() {
    let changed = Tx {
        version: 2,
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Tx::sequence(1000)
    };
    path("Right(@SIG1)")
        .signed_tx(tx_with(2, 1000))
        .tx(changed)
        .rejects();
}
