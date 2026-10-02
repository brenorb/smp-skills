// Offline execution tests for the C05 escrow contract.
//
// Parties: sender = PK1, recipient = PK2, escrow = PK3.
// The fixture signs the real Simplicity transaction digest, so every case
// runs the actual spending predicate in a real Elements environment.
mod common;
use common::{evaluate, Failure, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Deployment parameters (sender, recipient, escrow keys; 1000-block delay).
const PARAMS: [(&str, &str); 4] = [
    ("SENDER", "@PK1"),
    ("RECIPIENT", "@PK2"),
    ("ESCROW", "@PK3"),
    ("DELAY", "1000"),
];

// A spend transaction whose current input carries a BIP68 *block-based*
// relative lock of `blocks` blocks (bit 31 clear, bit 22 clear, value = blocks).
fn block_tx(blocks: u32) -> Tx {
    Tx { sequence: blocks, ..Tx::default() }
}

// Assert a genuine execution-stage rejection (not a fixture/type miss).
fn reject(err: Result<(), Failure>) -> Failure {
    let f = err.expect_err("expected the spend to be rejected");
    assert_eq!(f.stage, "execution", "expected an execution-stage rejection, got {f:?}");
    f
}

// --- Cooperative release (Left): any two of the three keys sign immediately.

#[test]
fn agree_sender_and_recipient() {
    let w = [("SPEND", "Left(Some(@SIG1), Some(@SIG2), None)")];
    assert!(evaluate(SOURCE, &PARAMS, &w, Tx::default()).is_ok());
}

#[test]
fn agree_sender_and_escrow() {
    let w = [("SPEND", "Left(Some(@SIG1), None, Some(@SIG3))")];
    assert!(evaluate(SOURCE, &PARAMS, &w, Tx::default()).is_ok());
}

#[test]
fn agree_recipient_and_escrow() {
    let w = [("SPEND", "Left(None, Some(@SIG2), Some(@SIG3))")];
    assert!(evaluate(SOURCE, &PARAMS, &w, Tx::default()).is_ok());
}

#[test]
fn agree_zero_signatures_rejected() {
    let w = [("SPEND", "Left(None, None, None)")];
    reject(evaluate(SOURCE, &PARAMS, &w, Tx::default()));
}

#[test]
fn agree_single_sender_rejected() {
    let w = [("SPEND", "Left(Some(@SIG1), None, None)")];
    reject(evaluate(SOURCE, &PARAMS, &w, Tx::default()));
}

#[test]
fn agree_single_recipient_rejected() {
    let w = [("SPEND", "Left(None, Some(@SIG2), None)")];
    reject(evaluate(SOURCE, &PARAMS, &w, Tx::default()));
}

#[test]
fn agree_single_escrow_rejected() {
    // The escrow key must not be able to spend alone.
    let w = [("SPEND", "Left(None, None, Some(@SIG3))")];
    reject(evaluate(SOURCE, &PARAMS, &w, Tx::default()));
}

#[test]
fn agree_all_three_rejected() {
    // Exactly two is required, so a third present signature rejects.
    let w = [("SPEND", "Left(Some(@SIG1), Some(@SIG2), Some(@SIG3))")];
    reject(evaluate(SOURCE, &PARAMS, &w, Tx::default()));
}

#[test]
fn agree_present_invalid_signature_rejected() {
    // A present-but-invalid signature must reject even when another is valid.
    let w = [("SPEND", "Left(Some(@SIG1), Some(@INVALID), None)")];
    reject(evaluate(SOURCE, &PARAMS, &w, Tx::default()));
}

#[test]
fn agree_same_key_in_two_slots_rejected() {
    // Reusing one key in two slots cannot satisfy a 2-of-3.
    let w = [("SPEND", "Left(Some(@SIG1), Some(@SIG1), None)")];
    reject(evaluate(SOURCE, &PARAMS, &w, Tx::default()));
}

// --- Sender refund (Right): the sender alone, only after the relative delay.

#[test]
fn refund_at_delay() {
    let w = [("SPEND", "Right(@SIG1)")];
    assert!(evaluate(SOURCE, &PARAMS, &w, block_tx(1000)).is_ok());
}

#[test]
fn refund_above_delay() {
    let w = [("SPEND", "Right(@SIG1)")];
    assert!(evaluate(SOURCE, &PARAMS, &w, block_tx(2000)).is_ok());
}

#[test]
fn refund_below_delay_rejected() {
    let w = [("SPEND", "Right(@SIG1)")];
    reject(evaluate(SOURCE, &PARAMS, &w, block_tx(999)));
}

#[test]
fn refund_disabled_sequence_rejected() {
    // The default sequence 0xfffffffe sets the BIP68 disable bit.
    let w = [("SPEND", "Right(@SIG1)")];
    reject(evaluate(SOURCE, &PARAMS, &w, Tx::default()));
}

#[test]
fn refund_time_based_sequence_rejected() {
    // Bit 22 set => time-based lock; the refund requires a block-based lock.
    let w = [("SPEND", "Right(@SIG1)")];
    reject(evaluate(SOURCE, &PARAMS, &w, Tx { sequence: 0x0040_0000, ..Tx::default() }));
}

#[test]
fn refund_old_version_rejected() {
    // BIP68 relative locks require transaction version at least 2.
    let w = [("SPEND", "Right(@SIG1)")];
    reject(evaluate(SOURCE, &PARAMS, &w, Tx { version: 1, sequence: 1000, ..Tx::default() }));
}

#[test]
fn refund_other_input_delay_ignored() {
    // A large sequence on a different input must not satisfy this input's delay.
    let w = [("SPEND", "Right(@SIG1)")];
    reject(evaluate(
        SOURCE,
        &PARAMS,
        &w,
        Tx { sequence: 999, other_sequence: Some(2000), ..Tx::default() },
    ));
}

#[test]
fn refund_recipient_key_rejected() {
    // The refund branch only accepts the sender key, even with a valid delay.
    let w = [("SPEND", "Right(@SIG2)")];
    reject(evaluate(SOURCE, &PARAMS, &w, block_tx(1000)));
}

#[test]
fn refund_escrow_key_rejected() {
    // The escrow key must not be able to spend alone, even via the refund path.
    let w = [("SPEND", "Right(@SIG3)")];
    reject(evaluate(SOURCE, &PARAMS, &w, block_tx(1000)));
}

#[test]
fn refund_commits_to_outputs() {
    // The signature is over the full transaction digest; mutating an output
    // after signing invalidates it.
    let w = [("SPEND", "Right(@SIG1)")];
    reject(evaluate(
        SOURCE,
        &PARAMS,
        &w,
        Tx { mutate_output_after_signing: true, sequence: 1000, ..Tx::default() },
    ));
}
