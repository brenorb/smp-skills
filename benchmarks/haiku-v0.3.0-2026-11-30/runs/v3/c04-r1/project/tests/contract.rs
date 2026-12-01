mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Test secret 1 is A (generator point) and secret 2 is B (2G), matching the request's literals.
const A: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const B: &str = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

/// Cooperation branch: sender A signs and recipient B signs.
fn coop<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
        .witness("SENDER_SIG", "@SIG1")
        .witness("RECIPIENT_SIG", "Some(@SIG2)")
}

/// Recovery branch: sender A signs, no recipient signature.
fn recovery<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
        .witness("SENDER_SIG", "@SIG1")
        .witness("RECIPIENT_SIG", "None")
}

/// Transaction with a non-final sequence (height lock active) and the given raw locktime.
fn lock(locktime: u32) -> Tx {
    Tx { locktime, ..Tx::sequence(0xfffffffe) }
}

#[test]
fn test_keys_are_secrets_one_and_two() {
    assert_eq!(common::pubkey(1).trim_start_matches("0x"), A);
    assert_eq!(common::pubkey(2).trim_start_matches("0x"), B);
}

// ---- Cooperation: both signatures, no time restriction ----

#[test]
fn cooperation_accepts_default_transaction() {
    coop().accepts();
}

#[test]
fn cooperation_accepts_final_sequence_and_zero_locktime() {
    coop().tx(Tx { locktime: 0, ..Tx::sequence(0xffffffff) }).accepts();
}

#[test]
fn cooperation_accepts_below_height_threshold() {
    coop().tx(lock(0)).accepts();
    coop().tx(lock(999)).accepts();
}

#[test]
fn cooperation_accepts_at_and_above_height_threshold() {
    coop().tx(lock(1000)).accepts();
    coop().tx(lock(123_456)).accepts();
}

#[test]
fn cooperation_accepts_time_based_locktime() {
    coop().tx(lock(500_000_000)).accepts();
    coop().tx(lock(u32::MAX)).accepts();
}

#[test]
fn cooperation_rejects_invalid_recipient_signature() {
    coop().witness("RECIPIENT_SIG", "Some(@INVALID)").rejects();
}

#[test]
fn cooperation_rejects_recipient_signed_by_third_party() {
    coop().witness("RECIPIENT_SIG", "Some(@SIG3)").rejects();
}

#[test]
fn cooperation_rejects_sender_key_as_recipient() {
    coop().witness("RECIPIENT_SIG", "Some(@SIG1)").rejects();
}

#[test]
fn cooperation_rejects_invalid_sender_signature() {
    coop().witness("SENDER_SIG", "@INVALID").rejects();
}

#[test]
fn cooperation_rejects_third_party_sender_signature() {
    coop().witness("SENDER_SIG", "@SIG3").rejects();
}

#[test]
fn cooperation_rejects_recipient_key_as_sender() {
    coop().witness("SENDER_SIG", "@SIG2").rejects();
}

#[test]
fn cooperation_rejects_swapped_signatures() {
    coop()
        .witness("SENDER_SIG", "@SIG2")
        .witness("RECIPIENT_SIG", "Some(@SIG1)")
        .rejects();
}

#[test]
fn cooperation_signature_covers_outputs() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    coop().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn cooperation_signature_covers_locktime() {
    coop().signed_tx(lock(0)).tx(lock(1000)).rejects();
}

#[test]
fn cooperation_accepts_extra_input_without_restriction() {
    let more = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    coop().tx(more.clone()).accepts();
    // The signature commits to every input, so signing the two-input base and executing the variant must reject.
    coop().signed_tx(Tx::default()).tx(more).rejects();
}

// ---- Recovery: sender signature and effective height lock >= 1000 ----

#[test]
fn recovery_accepts_at_height_threshold() {
    recovery().tx(lock(1000)).accepts();
}

#[test]
fn recovery_accepts_above_height_threshold() {
    recovery().tx(lock(1001)).accepts();
    recovery().tx(lock(499_999_999)).accepts();
}

#[test]
fn recovery_accepts_when_another_input_is_nonfinal() {
    // The executing input is final, but another input is non-final, so the transaction lock is effective.
    let tx = Tx {
        locktime: 1000,
        inputs: vec![
            Input { sequence: 0xffffffff, ..Default::default() },
            Input { txid: [9; 32], sequence: 0xfffffffe, ..Default::default() },
        ],
        ..Default::default()
    };
    recovery().tx(tx).accepts();
}

#[test]
fn recovery_rejects_below_height_threshold() {
    recovery().tx(lock(999)).rejects();
}

#[test]
fn recovery_rejects_zero_locktime() {
    recovery().tx(lock(0)).rejects();
}

#[test]
fn recovery_rejects_final_sequence_even_with_high_locktime() {
    // Final sequences disable the effective transaction lock, so the effective height is zero.
    recovery().tx(Tx { locktime: 1000, ..Tx::sequence(0xffffffff) }).rejects();
    recovery().tx(Tx { locktime: 5000, ..Tx::sequence(0xffffffff) }).rejects();
}

#[test]
fn recovery_rejects_time_based_locktime() {
    // Raw locktime at or above 500000000 is a time lock; the effective height is zero.
    recovery().tx(lock(500_000_000)).rejects();
    recovery().tx(lock(u32::MAX)).rejects();
}

#[test]
fn recovery_rejects_invalid_sender_signature() {
    recovery().witness("SENDER_SIG", "@INVALID").tx(lock(1000)).rejects();
}

#[test]
fn recovery_rejects_third_party_sender_signature() {
    recovery().witness("SENDER_SIG", "@SIG3").tx(lock(1000)).rejects();
}

#[test]
fn recovery_rejects_recipient_key_as_sender() {
    recovery().witness("SENDER_SIG", "@SIG2").tx(lock(1000)).rejects();
}

#[test]
fn recovery_signature_covers_locktime() {
    recovery().signed_tx(lock(1000)).tx(lock(2000)).rejects();
    recovery().signed_tx(lock(1000)).tx(lock(999)).rejects();
}

#[test]
fn recovery_signature_covers_outputs() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        locktime: 1000,
        ..Tx::sequence(0xfffffffe)
    };
    recovery().signed_tx(lock(1000)).tx(changed).rejects();
}

#[test]
fn recovery_accepts_unrestricted_outputs_and_extra_input() {
    // Outputs, amounts and extra inputs are not restricted by the policy.
    let tx = Tx {
        locktime: 1000,
        inputs: vec![
            Input { sequence: 0xfffffffe, ..Default::default() },
            Input { txid: [9; 32], ..Default::default() },
        ],
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    recovery().signed_tx(tx.clone()).tx(tx).accepts();
}
