mod common;
use common::{evaluate, Failure, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Literal deployment keys requested for this escrow: sender A, recipient B, escrow C.
const KEY_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const KEY_B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const KEY_C: &str = "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9";

// Template instantiation with fixture keys (secrets 1, 2, 3) so that valid signatures can be produced.
const FIXTURE_PARAMS: [(&str, &str); 3] = [("SENDER", "@PK1"), ("RECIPIENT", "@PK2"), ("ESCROW", "@PK3")];

const LITERAL_PARAMS: [(&str, &str); 3] = [("SENDER", KEY_A), ("RECIPIENT", KEY_B), ("ESCROW", KEY_C)];

fn run(params: &[(&str, &str)], path: &str, tx: Tx) -> Result<(), Failure> {
    evaluate(SOURCE, params, &[("PATH", path)], tx)
}

fn accepted(path: &str, tx: Tx) {
    if let Err(e) = run(&FIXTURE_PARAMS, path, tx) {
        panic!("expected acceptance for {path}, got {e:?}");
    }
}

fn rejected(path: &str, tx: Tx) {
    match run(&FIXTURE_PARAMS, path, tx) {
        Ok(()) => panic!("expected rejection for {path}, but it was accepted"),
        Err(e) => assert_eq!(e.stage, "execution", "unexpected non-execution failure: {e:?}"),
    }
}

fn tx_seq(sequence: u32) -> Tx {
    Tx { sequence, ..Tx::default() }
}

// ---------- Cooperation: exactly two valid signatures among slots (A, B, C) ----------

#[test]
fn cooperate_sender_and_recipient_accepted() {
    accepted("Left((Some(@SIG1), Some(@SIG2), None))", Tx::default());
}

#[test]
fn cooperate_sender_and_escrow_accepted() {
    accepted("Left((Some(@SIG1), None, Some(@SIG3)))", Tx::default());
}

#[test]
fn cooperate_recipient_and_escrow_accepted() {
    accepted("Left((None, Some(@SIG2), Some(@SIG3)))", Tx::default());
}

#[test]
fn cooperate_has_no_time_restriction() {
    // Final sequence, zero locktime, and version 1: no relative or absolute lock applies.
    let tx = Tx { sequence: 0xffff_ffff, version: 1, locktime: 0, ..Tx::default() };
    accepted("Left((Some(@SIG1), Some(@SIG2), None))", tx);
}

#[test]
fn cooperate_zero_signatures_rejected() {
    rejected("Left((None, None, None))", Tx::default());
}

#[test]
fn cooperate_one_signature_rejected() {
    rejected("Left((Some(@SIG1), None, None))", Tx::default());
    rejected("Left((None, Some(@SIG2), None))", Tx::default());
    rejected("Left((None, None, Some(@SIG3)))", Tx::default());
}

#[test]
fn cooperate_escrow_key_alone_rejected() {
    rejected("Left((None, None, Some(@SIG3)))", Tx::default());
}

#[test]
fn cooperate_three_valid_signatures_rejected() {
    // Exactly two is required, so a third valid present signature must reject.
    rejected("Left((Some(@SIG1), Some(@SIG2), Some(@SIG3)))", Tx::default());
}

#[test]
fn cooperate_invalid_present_signature_rejected() {
    rejected("Left((Some(@INVALID), Some(@SIG2), None))", Tx::default());
    rejected("Left((Some(@SIG1), Some(@INVALID), None))", Tx::default());
    rejected("Left((None, Some(@SIG2), Some(@INVALID)))", Tx::default());
}

#[test]
fn cooperate_two_valid_plus_invalid_third_rejected() {
    // Count is two, but a present invalid signature must still reject.
    rejected("Left((Some(@SIG1), Some(@SIG2), Some(@INVALID)))", Tx::default());
}

#[test]
fn cooperate_signature_in_wrong_slot_rejected() {
    // Recipient's signature placed in the sender slot does not verify under A.
    rejected("Left((Some(@SIG2), Some(@SIG1), None))", Tx::default());
    rejected("Left((Some(@SIG3), None, Some(@SIG1)))", Tx::default());
}

#[test]
fn cooperate_altered_transaction_rejected() {
    let tx = Tx { mutate_output_after_signing: true, ..Tx::default() };
    rejected("Left((Some(@SIG1), Some(@SIG2), None))", tx);
}

// ---------- Recovery: sender signature plus aggregate relative distance >= 1000 ----------

#[test]
fn recover_with_current_input_distance_1000_accepted() {
    accepted("Right(@SIG1)", tx_seq(1000));
}

#[test]
fn recover_with_distance_1001_accepted() {
    accepted("Right(@SIG1)", tx_seq(1001));
}

#[test]
fn recover_with_distance_999_rejected() {
    rejected("Right(@SIG1)", tx_seq(999));
}

#[test]
fn recover_with_no_relative_lock_rejected() {
    // Default sequence 0xfffffffe is final for relative-lock purposes: distance zero.
    rejected("Right(@SIG1)", Tx::default());
    rejected("Right(@SIG1)", tx_seq(0xffff_ffff));
}

#[test]
fn recover_time_based_sequence_rejected() {
    // Bit 22 set: time-based lock, so block distance is not counted.
    rejected("Right(@SIG1)", tx_seq(0x0040_0000 | 1000));
}

#[test]
fn recover_disabled_sequence_rejected() {
    // Bit 31 set: relative lock disabled.
    rejected("Right(@SIG1)", tx_seq(0x8000_0000 | 1000));
}

#[test]
fn recover_old_transaction_version_rejected() {
    let tx = Tx { version: 1, sequence: 1000, ..Tx::default() };
    rejected("Right(@SIG1)", tx);
}

#[test]
fn recover_distance_satisfied_by_other_input_accepted() {
    // Aggregate check: another input with distance 1000 satisfies the requirement for the spend.
    let tx = Tx { sequence: 0xfffffffe, other_sequence: Some(1000), ..Tx::default() };
    accepted("Right(@SIG1)", tx);
}

#[test]
fn recover_current_input_below_but_other_above_accepted() {
    let tx = Tx { sequence: 500, other_sequence: Some(1200), ..Tx::default() };
    accepted("Right(@SIG1)", tx);
}

#[test]
fn recover_other_input_time_based_or_disabled_rejected() {
    let time = Tx { sequence: 0xfffffffe, other_sequence: Some(0x0040_0000 | 5000), ..Tx::default() };
    rejected("Right(@SIG1)", time);
    let disabled = Tx { sequence: 0xfffffffe, other_sequence: Some(0x8000_0000 | 5000), ..Tx::default() };
    rejected("Right(@SIG1)", disabled);
}

#[test]
fn recover_other_input_below_threshold_rejected() {
    let tx = Tx { sequence: 999, other_sequence: Some(999), ..Tx::default() };
    rejected("Right(@SIG1)", tx);
}

#[test]
fn recover_non_sender_signature_rejected() {
    rejected("Right(@SIG2)", tx_seq(1000));
    rejected("Right(@SIG3)", tx_seq(1000));
}

#[test]
fn recover_invalid_signature_rejected() {
    rejected("Right(@INVALID)", tx_seq(1000));
}

#[test]
fn recover_altered_transaction_rejected() {
    let tx = Tx { sequence: 1000, mutate_output_after_signing: true, ..Tx::default() };
    rejected("Right(@SIG1)", tx);
}

// ---------- Literal deployment (sender A, recipient B, escrow C) ----------
// The fixture's secrets 1, 2, 3 produce public keys G, 2G, 3G, whose x-only encodings are A, B, C.
// So the literal instance can be exercised with the fixture signers (@SIG1..@SIG3 = keys for A, B, C).
// These keys are publicly known test scalars; the literal instance is not a live escrow.

fn run_literal(path: &str, tx: Tx) -> Result<(), Failure> {
    run(&LITERAL_PARAMS, path, tx)
}

#[test]
fn literal_instance_cooperate_a_b_accepted() {
    run_literal("Left((Some(@SIG1), Some(@SIG2), None))", Tx::default())
        .unwrap_or_else(|e| panic!("expected acceptance under literal A/B: {e:?}"));
}

#[test]
fn literal_instance_cooperate_b_c_accepted() {
    run_literal("Left((None, Some(@SIG2), Some(@SIG3)))", Tx::default())
        .unwrap_or_else(|e| panic!("expected acceptance under literal B/C: {e:?}"));
}

#[test]
fn literal_instance_recover_accepted_with_distance_1000() {
    run_literal("Right(@SIG1)", tx_seq(1000))
        .unwrap_or_else(|e| panic!("expected recovery acceptance under literal A: {e:?}"));
}

#[test]
fn literal_instance_without_signatures_rejected() {
    let r = run_literal("Left((None, None, None))", Tx::default());
    assert_eq!(r.unwrap_err().stage, "execution");
}

#[test]
fn literal_instance_single_signature_rejected() {
    let r = run_literal("Left((Some(@SIG1), None, None))", Tx::default());
    assert_eq!(r.unwrap_err().stage, "execution");
}

#[test]
fn literal_instance_recover_below_delay_rejected() {
    let r = run_literal("Right(@SIG1)", tx_seq(999));
    assert_eq!(r.unwrap_err().stage, "execution");
}

#[test]
fn literal_instance_recover_by_non_sender_rejected() {
    let r = run_literal("Right(@SIG2)", tx_seq(1000));
    assert_eq!(r.unwrap_err().stage, "execution");
}

#[test]
fn literal_instance_invalid_signature_rejected() {
    let r = run_literal("Right(@INVALID)", tx_seq(1000));
    assert_eq!(r.unwrap_err().stage, "execution");
}
