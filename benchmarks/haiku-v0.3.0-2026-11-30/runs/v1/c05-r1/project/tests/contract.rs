mod common;
use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Deployment keys. Fixture secrets 1, 2, 3 are the scalars for these
// x-only keys (1G, 2G, 3G), so @PK1/@SIG1 = A, @PK2/@SIG2 = B, @PK3/@SIG3 = C.
const A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const C: &str = "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9";

const PARAMS: [(&str, &str); 3] = [("SENDER", A), ("RECIPIENT", B), ("ESCROW", C)];

fn tx_with_sequence(sequence: u32) -> Tx {
    Tx { sequence, ..Tx::default() }
}

fn accept(label: &str, witness: &str, tx: Tx) {
    let result = evaluate(SOURCE, &PARAMS, &[("PATH", witness)], tx);
    assert!(result.is_ok(), "{label}: expected acceptance, got {result:?}");
}

fn reject(label: &str, witness: &str, tx: Tx) {
    match evaluate(SOURCE, &PARAMS, &[("PATH", witness)], tx) {
        Ok(()) => panic!("{label}: expected rejection, but the spend was accepted"),
        Err(e) => assert_eq!(e.stage, "execution", "{label}: unexpected failure {e:?}"),
    }
}

// ---- Cooperation: exactly two of three optional signatures ----

#[test]
fn cooperation_each_two_of_three_pair_accepts() {
    let tx = Tx::default();
    accept("A+B", "Left((Some(@SIG1), Some(@SIG2), None))", tx);
    accept("A+C", "Left((Some(@SIG1), None, Some(@SIG3)))", tx);
    accept("B+C", "Left((None, Some(@SIG2), Some(@SIG3)))", tx);
}

#[test]
fn cooperation_all_three_valid_rejects() {
    reject("A+B+C", "Left((Some(@SIG1), Some(@SIG2), Some(@SIG3)))", Tx::default());
}

#[test]
fn cooperation_fewer_than_two_rejects() {
    let tx = Tx::default();
    reject("none", "Left((None, None, None))", tx);
    reject("A only", "Left((Some(@SIG1), None, None))", tx);
    reject("B only", "Left((None, Some(@SIG2), None))", tx);
    reject("escrow C only (no unilateral path)", "Left((None, None, Some(@SIG3)))", tx);
}

#[test]
fn cooperation_invalid_present_signature_rejects() {
    let tx = Tx::default();
    // Invalid extra signature alongside a valid pair.
    reject("A+B+invalid", "Left((Some(@SIG1), Some(@SIG2), Some(@INVALID)))", tx);
    reject("invalid+B+C", "Left((Some(@INVALID), Some(@SIG2), Some(@SIG3)))", tx);
    // Invalid signature in one of the two counted slots.
    reject("A invalid + B", "Left((Some(@INVALID), Some(@SIG2), None))", tx);
    // Signature from a non-party key (fixture key 4) in a slot.
    reject("non-party key 4 + B", "Left((Some(@SIG4), Some(@SIG2), None))", tx);
}

#[test]
fn cooperation_signature_in_wrong_slot_rejects() {
    // Slots are ordered A, B, C: B's signature in A's slot does not verify.
    reject("swapped A/B", "Left((Some(@SIG2), Some(@SIG1), None))", Tx::default());
}

#[test]
fn cooperation_has_no_time_restriction() {
    // Version 1 and a final sequence: no relative or absolute lock is needed.
    let tx = Tx { version: 1, sequence: 0xffff_ffff, ..Tx::default() };
    accept("cooperation without any lock", "Left((Some(@SIG1), Some(@SIG2), None))", tx);
}

#[test]
fn cooperation_rejects_altered_transaction() {
    let tx = Tx { mutate_output_after_signing: true, ..Tx::default() };
    reject("altered output", "Left((Some(@SIG1), Some(@SIG2), None))", tx);
}

// ---- Recovery: sender A signature plus aggregate relative distance >= 1000 ----

#[test]
fn recovery_accepts_at_and_above_threshold() {
    accept("sequence 1000", "Right(@SIG1)", tx_with_sequence(1000));
    accept("sequence 1001", "Right(@SIG1)", tx_with_sequence(1001));
    accept("sequence 65535", "Right(@SIG1)", tx_with_sequence(65535));
}

#[test]
fn recovery_rejects_below_threshold() {
    reject("sequence 999", "Right(@SIG1)", tx_with_sequence(999));
    reject("sequence 0", "Right(@SIG1)", tx_with_sequence(0));
}

#[test]
fn recovery_default_disabled_sequence_rejects() {
    // Default 0xfffffffe has bit 31 set: disabled, so distance is zero.
    reject("disabled sequence", "Right(@SIG1)", Tx::default());
}

#[test]
fn recovery_time_based_sequence_does_not_count() {
    // bit 22 set: time-based, not a block distance.
    let time_based = (1 << 22) | 2000;
    reject("time-based current input", "Right(@SIG1)", tx_with_sequence(time_based));
}

#[test]
fn recovery_other_input_can_satisfy_distance() {
    // Current input has sequence 0 (distance 0); another input has 1000.
    let tx = Tx { sequence: 0, other_sequence: Some(1000), ..Tx::default() };
    accept("other input supplies distance", "Right(@SIG1)", tx);
}

#[test]
fn recovery_other_input_below_threshold_rejects() {
    let tx = Tx { sequence: 0, other_sequence: Some(999), ..Tx::default() };
    reject("other input 999", "Right(@SIG1)", tx);
}

#[test]
fn recovery_other_input_time_based_or_disabled_does_not_count() {
    let time_based = Tx { sequence: 0, other_sequence: Some((1 << 22) | 2000), ..Tx::default() };
    reject("other time-based 2000", "Right(@SIG1)", time_based);
    let disabled = Tx { sequence: 0, other_sequence: Some(0x8000_0000 | 2000), ..Tx::default() };
    reject("other disabled 2000", "Right(@SIG1)", disabled);
}

#[test]
fn recovery_old_transaction_version_rejects() {
    let v1 = Tx { version: 1, sequence: 1000, ..Tx::default() };
    reject("version 1 current input", "Right(@SIG1)", v1);
    let v1_other = Tx { version: 1, sequence: 0, other_sequence: Some(1000), ..Tx::default() };
    reject("version 1 other input", "Right(@SIG1)", v1_other);
}

#[test]
fn recovery_requires_sender_signature() {
    let tx = tx_with_sequence(1000);
    reject("recipient B signature", "Right(@SIG2)", tx);
    reject("escrow C signature", "Right(@SIG3)", tx);
    reject("invalid signature", "Right(@INVALID)", tx);
}

#[test]
fn recovery_rejects_altered_transaction() {
    let tx = Tx { sequence: 1000, mutate_output_after_signing: true, ..Tx::default() };
    reject("altered output", "Right(@SIG1)", tx);
}
