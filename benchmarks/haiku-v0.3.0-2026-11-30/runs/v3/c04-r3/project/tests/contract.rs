mod common;
use common::{Output, Spend, Tx};

// Sender A = secret 1 (@PK1, @SIG1); recipient B = secret 2 (@PK2, @SIG2).
const SOURCE: &str = include_str!("../simf/contract.simf");

/// Cooperation: sender A and recipient B both sign.
fn cooperate<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
        .witness("SENDER_SIG", "@SIG1")
        .witness("RECIPIENT_SIG", "Some(@SIG2)")
}

/// Recovery: sender A signs, no recipient signature.
fn recover<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
        .witness("SENDER_SIG", "@SIG1")
        .witness("RECIPIENT_SIG", "None")
}

/// Executing input with nonfinal sequence, so a height lock is enforced.
fn locked(locktime: u32) -> Tx {
    Tx { locktime, ..Tx::sequence(0) }
}

// ---------- Cooperation branch ----------

#[test]
fn cooperation_accepts_both_signatures() {
    cooperate().accepts();
}

#[test]
fn cooperation_has_no_time_restriction() {
    cooperate().tx(Tx::sequence(0)).accepts();
    cooperate().tx(locked(0)).accepts();
    cooperate().tx(locked(999)).accepts();
    cooperate().tx(locked(1000)).accepts();
    cooperate().tx(locked(1001)).accepts();
    cooperate().tx(locked(500000000)).accepts();
}

#[test]
fn cooperation_accepts_unrequested_output_changes_when_signed() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    cooperate().signed_tx(changed.clone()).tx(changed).accepts();
}

#[test]
fn cooperation_rejects_invalid_recipient_signature() {
    cooperate().witness("RECIPIENT_SIG", "Some(@INVALID)").rejects();
}

#[test]
fn cooperation_rejects_sender_key_in_recipient_slot() {
    cooperate().witness("RECIPIENT_SIG", "Some(@SIG1)").rejects();
}

#[test]
fn cooperation_rejects_recipient_key_as_sender() {
    cooperate().witness("SENDER_SIG", "@SIG2").rejects();
}

#[test]
fn cooperation_rejects_invalid_sender_signature() {
    cooperate().witness("SENDER_SIG", "@INVALID").rejects();
}

#[test]
fn cooperation_rejects_recipient_signature_over_other_transaction() {
    // Both signatures were made over the base transaction; executing a
    // changed transaction must fail.
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    cooperate().signed_tx(Tx::default()).tx(changed).rejects();
}

// ---------- Recovery branch ----------

#[test]
fn recovery_accepts_at_exact_lower_bound() {
    recover().tx(locked(1000)).accepts();
}

#[test]
fn recovery_accepts_above_lower_bound() {
    recover().tx(locked(1001)).accepts();
    recover().tx(locked(123_456)).accepts();
}

#[test]
fn recovery_accepts_unrequested_output_changes_when_signed() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        locktime: 1000,
        ..Tx::sequence(0)
    };
    recover().tx(changed).accepts();
}

#[test]
fn recovery_rejects_below_lower_bound() {
    recover().tx(locked(999)).rejects();
    recover().tx(locked(1)).rejects();
}

#[test]
fn recovery_rejects_zero_height_lock() {
    recover().tx(locked(0)).rejects();
}

#[test]
fn recovery_rejects_final_sequence_even_with_locktime() {
    // A final sequence disables the transaction's locktime.
    recover().tx(Tx { locktime: 1000, ..Tx::sequence(0xffff_ffff) }).rejects();
}

#[test]
fn recovery_rejects_time_locktime_not_height() {
    // Raw lock time >= 500000000 is a time lock: effective height is zero.
    recover().tx(locked(500_000_000)).rejects();
}

#[test]
fn recovery_rejects_invalid_sender_signature() {
    recover().witness("SENDER_SIG", "@INVALID").tx(locked(1000)).rejects();
}

#[test]
fn recovery_rejects_recipient_key_as_sender() {
    recover().witness("SENDER_SIG", "@SIG2").tx(locked(1000)).rejects();
}

#[test]
fn recovery_rejects_signature_over_other_transaction() {
    let changed = Tx { locktime: 1000, ..Tx::sequence(0) };
    recover().signed_tx(Tx::default()).tx(changed).rejects();
}
