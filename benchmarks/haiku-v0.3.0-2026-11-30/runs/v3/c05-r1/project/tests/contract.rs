mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Test keys: @PK1 = A, @PK2 = B, @PK3 = C (secrets 1, 2, 3 match the fixed literals).
// Witness literal shape: Either<(Option<Signature> A, Option<Signature> B, Option<Signature> C), Signature>.

const COOP_AB: &str = "Left((Some(@SIG1), Some(@SIG2), None))";
const COOP_AC: &str = "Left((Some(@SIG1), None, Some(@SIG3)))";
const COOP_BC: &str = "Left((None, Some(@SIG2), Some(@SIG3)))";
const COOP_ABC: &str = "Left((Some(@SIG1), Some(@SIG2), Some(@SIG3)))";
const COOP_NONE: &str = "Left((None, None, None))";
const RECOVER_A: &str = "Right(@SIG1)";

const TIME_BASED_1000: u32 = (1 << 22) | 1000;

fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
}

fn changed_outputs() -> Tx {
    Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    }
}

// ---------- Cooperation: exactly two valid signatures in slots A, B, C ----------

#[test]
fn coop_sender_recipient_accepts() {
    spend().witness("PATH", COOP_AB).accepts();
}

#[test]
fn coop_sender_escrow_accepts() {
    spend().witness("PATH", COOP_AC).accepts();
}

#[test]
fn coop_recipient_escrow_accepts() {
    spend().witness("PATH", COOP_BC).accepts();
}

#[test]
fn coop_all_three_signatures_rejects() {
    spend().witness("PATH", COOP_ABC).rejects();
}

#[test]
fn coop_no_signatures_rejects() {
    spend().witness("PATH", COOP_NONE).rejects();
}

#[test]
fn coop_single_signature_rejects() {
    spend().witness("PATH", "Left((Some(@SIG1), None, None))").rejects();
    spend().witness("PATH", "Left((None, Some(@SIG2), None))").rejects();
    spend().witness("PATH", "Left((None, None, Some(@SIG3)))").rejects();
}

#[test]
fn coop_escrow_key_alone_rejects() {
    spend().witness("PATH", "Left((None, None, Some(@SIG3)))").rejects();
}

#[test]
fn coop_signature_in_wrong_slot_rejects() {
    // B's signature in slot A, A's signature in slot B.
    spend().witness("PATH", "Left((Some(@SIG2), Some(@SIG1), None))").rejects();
    // C's signature in slot B, with the sender slot empty.
    spend().witness("PATH", "Left((None, Some(@SIG3), Some(@SIG1)))").rejects();
}

#[test]
fn coop_invalid_present_signature_rejects() {
    // An invalid third signature rejects even with two valid ones.
    spend().witness("PATH", "Left((Some(@SIG1), Some(@SIG2), Some(@INVALID)))").rejects();
    // An invalid signature in one of the two counted slots rejects.
    spend().witness("PATH", "Left((Some(@SIG1), Some(@INVALID), None))").rejects();
    spend().witness("PATH", "Left((Some(@INVALID), Some(@SIG2), None))").rejects();
    spend().witness("PATH", "Left((None, Some(@INVALID), Some(@SIG3)))").rejects();
}

#[test]
fn coop_has_no_time_restriction() {
    spend().witness("PATH", COOP_AB).tx(Tx::sequence(0)).accepts();
    spend().witness("PATH", COOP_AB).tx(Tx { version: 1, locktime: 0, ..Tx::sequence(0) }).accepts();
    spend().witness("PATH", COOP_AB).tx(Tx::locktime(500)).accepts();
    spend().witness("PATH", COOP_BC).tx(Tx { locktime: 600_000_000, ..Tx::sequence(0) }).accepts();
}

#[test]
fn coop_does_not_restrict_outputs() {
    spend().witness("PATH", COOP_AB).tx(changed_outputs()).accepts();
}

#[test]
fn coop_signature_covers_outputs() {
    spend().witness("PATH", COOP_AB).signed_tx(Tx::default()).tx(changed_outputs()).rejects();
}

// ---------- Recovery: sender signature and aggregate relative distance >= 1000 ----------

#[test]
fn recover_at_threshold_accepts() {
    spend().witness("PATH", RECOVER_A).tx(Tx::sequence(1000)).accepts();
}

#[test]
fn recover_above_threshold_accepts() {
    spend().witness("PATH", RECOVER_A).tx(Tx::sequence(1001)).accepts();
    spend().witness("PATH", RECOVER_A).tx(Tx::sequence(0xffff)).accepts();
}

#[test]
fn recover_below_threshold_rejects() {
    spend().witness("PATH", RECOVER_A).tx(Tx::sequence(999)).rejects();
    spend().witness("PATH", RECOVER_A).tx(Tx::sequence(1)).rejects();
    spend().witness("PATH", RECOVER_A).tx(Tx::sequence(0)).rejects();
}

#[test]
fn recover_disabled_sequence_rejects() {
    // Default input sequence 0xfffffffe has bit31 set: relative lock disabled.
    spend().witness("PATH", RECOVER_A).rejects();
    spend().witness("PATH", RECOVER_A).tx(Tx::sequence(0xffff_ffff)).rejects();
}

#[test]
fn recover_time_based_sequence_rejects() {
    spend().witness("PATH", RECOVER_A).tx(Tx::sequence(TIME_BASED_1000)).rejects();
}

#[test]
fn recover_version_one_rejects() {
    spend().witness("PATH", RECOVER_A).tx(Tx { version: 1, ..Tx::sequence(1000) }).rejects();
}

#[test]
fn recover_qualifying_sequence_on_other_input_accepts() {
    let other = Tx {
        inputs: vec![Input { sequence: 0, ..Default::default() }, Input { sequence: 1000, ..Default::default() }],
        ..Default::default()
    };
    spend().witness("PATH", RECOVER_A).tx(other).accepts();
}

#[test]
fn recover_other_input_below_threshold_rejects() {
    let other = Tx {
        inputs: vec![Input { sequence: 0, ..Default::default() }, Input { sequence: 999, ..Default::default() }],
        ..Default::default()
    };
    spend().witness("PATH", RECOVER_A).tx(other).rejects();
}

#[test]
fn recover_other_input_time_based_rejects() {
    let other = Tx {
        inputs: vec![
            Input { sequence: 0, ..Default::default() },
            Input { sequence: TIME_BASED_1000, ..Default::default() },
        ],
        ..Default::default()
    };
    spend().witness("PATH", RECOVER_A).tx(other).rejects();
}

#[test]
fn recover_other_input_disabled_rejects() {
    let other = Tx {
        inputs: vec![
            Input { sequence: 0, ..Default::default() },
            Input { sequence: 0x8000_0000 | 1000, ..Default::default() },
        ],
        ..Default::default()
    };
    spend().witness("PATH", RECOVER_A).tx(other).rejects();
}

#[test]
fn recover_current_input_age_not_required() {
    // The executing input has no age; the qualifying sequence belongs to input 1.
    let other = Tx {
        inputs: vec![Input { sequence: 0, ..Default::default() }, Input { sequence: 2000, ..Default::default() }],
        index: 0,
        ..Default::default()
    };
    spend().witness("PATH", RECOVER_A).tx(other).accepts();
}

#[test]
fn recover_wrong_signer_rejects() {
    spend().witness("PATH", "Right(@SIG2)").tx(Tx::sequence(1000)).rejects();
    spend().witness("PATH", "Right(@SIG3)").tx(Tx::sequence(1000)).rejects();
    spend().witness("PATH", "Right(@INVALID)").tx(Tx::sequence(1000)).rejects();
}

#[test]
fn recover_does_not_restrict_outputs() {
    spend().witness("PATH", RECOVER_A).tx(Tx { outputs: changed_outputs().outputs, ..Tx::sequence(1000) }).accepts();
}

#[test]
fn recover_signature_covers_outputs() {
    spend()
        .witness("PATH", RECOVER_A)
        .signed_tx(Tx::sequence(1000))
        .tx(Tx { outputs: changed_outputs().outputs, ..Tx::sequence(1000) })
        .rejects();
}
