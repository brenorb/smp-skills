mod common;
use common::{Input, Spend, Tx};

// Keys: A = @PK1 (sender), B = @PK2 (recipient), C = @PK3 (escrow). Fixed in the source as
// the sample literals A, B, C; these test keys are the same points.
const SOURCE: &str = include_str!("../simf/contract.simf");

fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
}

// Witness builders. Slot order is A, B, C.
fn coop(a: bool, b: bool, c: bool) -> String {
    let slot = |present: bool, n: usize| {
        if present { format!("Some(@SIG{n})") } else { "None".to_string() }
    };
    format!("Left(({}, {}, {}))", slot(a, 1), slot(b, 2), slot(c, 3))
}

fn recovery(signer: usize) -> String {
    format!("Right(@SIG{signer})")
}

fn input_with_sequence(sequence: u32, txid: u8) -> Input {
    Input { sequence, txid: [txid; 32], ..Default::default() }
}

// ---------- Cooperation: exactly two of three optional signatures ----------

#[test]
fn cooperation_accepts_each_pair() {
    spend().witness("PATH", &coop(true, true, false)).accepts(); // A + B
    spend().witness("PATH", &coop(true, false, true)).accepts(); // A + C
    spend().witness("PATH", &coop(false, true, true)).accepts(); // B + C
}

#[test]
fn cooperation_enumerates_all_presence_subsets() {
    for mask in 0..8u8 {
        let (a, b, c) = (mask & 1 != 0, mask & 2 != 0, mask & 4 != 0);
        let witness = coop(a, b, c);
        let count = [a, b, c].iter().filter(|p| **p).count();
        if count == 2 {
            spend().witness("PATH", &witness).accepts();
        } else {
            spend().witness("PATH", &witness).rejects();
        }
    }
}

#[test]
fn cooperation_rejects_three_signatures() {
    spend().witness("PATH", "Left((Some(@SIG1), Some(@SIG2), Some(@SIG3)))").rejects();
}

#[test]
fn cooperation_rejects_invalid_extra_signature() {
    // Two valid signatures plus an invalid third present one must reject.
    spend().witness("PATH", "Left((Some(@SIG1), Some(@SIG2), Some(@INVALID)))").rejects();
    spend().witness("PATH", "Left((Some(@INVALID), Some(@SIG2), None))").rejects();
    spend().witness("PATH", "Left((Some(@SIG1), Some(@INVALID), None))").rejects();
}

#[test]
fn cooperation_rejects_signature_from_wrong_key_in_slot() {
    // Slot A holds a signature by key 4 (not A).
    spend().witness("PATH", "Left((Some(@SIG4), Some(@SIG2), None))").rejects();
    // Slot B holds A's signature.
    spend().witness("PATH", "Left((Some(@SIG1), Some(@SIG1), None))").rejects();
    // Order matters: C's signature in slot B is not a valid B signature.
    spend().witness("PATH", "Left((None, Some(@SIG3), Some(@SIG2)))").rejects();
}

#[test]
fn cooperation_has_no_time_restriction() {
    let witness = coop(true, true, false);
    spend().witness("PATH", &witness).tx(Tx::sequence(0)).accepts();
    spend().witness("PATH", &witness).tx(Tx::locktime(123_456)).accepts();
    spend().witness("PATH", &witness).tx(Tx { version: 1, ..Tx::sequence(0xffff_ffff) }).accepts();
}

#[test]
fn cooperation_signature_covers_outputs() {
    use common::Output;
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    spend().witness("PATH", &coop(true, true, false)).signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn cooperation_signature_covers_every_input() {
    let more = Tx {
        inputs: vec![Input::default(), input_with_sequence(0xffff_fffe, 9)],
        ..Default::default()
    };
    spend().witness("PATH", &coop(true, true, false)).signed_tx(Tx::default()).tx(more.clone()).rejects();
    spend().witness("PATH", &coop(true, true, false)).tx(more).accepts();
}

// ---------- Recovery: sender signature and aggregate block distance >= 1000 ----------

#[test]
fn recovery_accepts_sender_at_exact_boundary() {
    spend().witness("PATH", &recovery(1)).tx(Tx::sequence(1000)).accepts();
}

#[test]
fn recovery_accepts_above_boundary() {
    spend().witness("PATH", &recovery(1)).tx(Tx::sequence(1001)).accepts();
    spend().witness("PATH", &recovery(1)).tx(Tx::sequence(0xffff)).accepts();
}

#[test]
fn recovery_rejects_below_boundary() {
    spend().witness("PATH", &recovery(1)).tx(Tx::sequence(999)).rejects();
    spend().witness("PATH", &recovery(1)).tx(Tx::sequence(0)).rejects();
}

#[test]
fn recovery_uses_low_16_bits_of_sequence() {
    // 0x000103e8: distance 1000 in the low 16 bits, bit 16 set and no disable/time flag.
    spend().witness("PATH", &recovery(1)).tx(Tx::sequence(0x0001_03e8)).accepts();
}

#[test]
fn recovery_rejects_disabled_sequence() {
    // Bit 31 disables the relative lock even with distance 1000 in the low bits.
    spend().witness("PATH", &recovery(1)).tx(Tx::sequence(0x8000_0000 | 1000)).rejects();
}

#[test]
fn recovery_rejects_time_based_sequence() {
    // Bit 22 selects time units: the block distance does not count.
    spend().witness("PATH", &recovery(1)).tx(Tx::sequence((1 << 22) | 1000)).rejects();
    spend().witness("PATH", &recovery(1)).tx(Tx::sequence((1 << 22) | 0xffff)).rejects();
}

#[test]
fn recovery_rejects_version_below_2() {
    let v1 = Tx { version: 1, ..Tx::sequence(1000) };
    spend().witness("PATH", &recovery(1)).tx(v1).rejects();
    let v0 = Tx { version: 0, ..Tx::sequence(0xffff) };
    spend().witness("PATH", &recovery(1)).tx(v0).rejects();
}

#[test]
fn recovery_accepts_delay_carried_by_another_input() {
    // Executing input 0 has no delay; input 1 carries distance 1000.
    let tx = Tx {
        inputs: vec![input_with_sequence(0xffff_fffe, 1), input_with_sequence(1000, 2)],
        ..Default::default()
    };
    spend().witness("PATH", &recovery(1)).tx(tx).accepts();
}

#[test]
fn recovery_takes_maximum_across_inputs() {
    let below = Tx {
        inputs: vec![input_with_sequence(500, 1), input_with_sequence(999, 2)],
        ..Default::default()
    };
    spend().witness("PATH", &recovery(1)).tx(below).rejects();

    let above = Tx {
        inputs: vec![input_with_sequence(500, 1), input_with_sequence(1200, 2)],
        ..Default::default()
    };
    spend().witness("PATH", &recovery(1)).tx(above).accepts();
}

#[test]
fn recovery_ignores_disabled_and_time_inputs_of_other_inputs() {
    let disabled_elsewhere = Tx {
        inputs: vec![input_with_sequence(0, 1), input_with_sequence(0x8000_0000 | 1000, 2)],
        ..Default::default()
    };
    spend().witness("PATH", &recovery(1)).tx(disabled_elsewhere).rejects();

    let time_elsewhere = Tx {
        inputs: vec![input_with_sequence(0, 1), input_with_sequence((1 << 22) | 1000, 2)],
        ..Default::default()
    };
    spend().witness("PATH", &recovery(1)).tx(time_elsewhere).rejects();
}

#[test]
fn recovery_requires_sender_signature() {
    spend().witness("PATH", &recovery(2)).tx(Tx::sequence(1000)).rejects(); // recipient
    spend().witness("PATH", &recovery(3)).tx(Tx::sequence(1000)).rejects(); // escrow alone
    spend().witness("PATH", "Right(@INVALID)").tx(Tx::sequence(1000)).rejects();
    spend().witness("PATH", "Right(@SIG4)").tx(Tx::sequence(1000)).rejects();
}

#[test]
fn recovery_has_no_unrequested_restrictions() {
    // Locktime, outputs and extra inputs are not restricted by the recovery branch.
    let tx = Tx { locktime: 77, ..Tx::sequence(1000) };
    spend().witness("PATH", &recovery(1)).tx(tx).accepts();
}

#[test]
fn recovery_signature_covers_outputs() {
    use common::Output;
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Tx::sequence(1000)
    };
    spend().witness("PATH", &recovery(1)).signed_tx(Tx::sequence(1000)).tx(changed).rejects();
}
