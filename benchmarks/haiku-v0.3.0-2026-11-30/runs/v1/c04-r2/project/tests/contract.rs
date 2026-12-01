mod common;
use common::{evaluate, Failure, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Sample fixed keys instantiated as the deployment parameters (sender A, recipient B).
const A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const ARGS: [(&str, &str); 2] = [("SENDER", A), ("RECIPIENT", B)];

// Fixture key 1 (secret 1) has x-only key G.x = A; fixture key 2 (secret 2) has x-only key 2G.x = B.
const COOP: [(&str, &str); 2] = [("SENDER_SIG", "@SIG1"), ("RECIPIENT_SIG", "Some(@SIG2)")];
const RECOVERY: [(&str, &str); 2] = [("SENDER_SIG", "@SIG1"), ("RECIPIENT_SIG", "None")];

fn tx(locktime: u32) -> Tx {
    Tx { locktime, ..Tx::default() }
}

fn accept(witness: &[(&str, &str)], t: Tx) {
    if let Err(e) = evaluate(SOURCE, &ARGS, witness, t) {
        panic!("expected acceptance, got {e:?}");
    }
}

fn reject(witness: &[(&str, &str)], t: Tx, stage: &str) {
    let e: Failure = evaluate(SOURCE, &ARGS, witness, t).expect_err("expected rejection");
    assert_eq!(e.stage, stage, "unexpected failure stage: {e:?}");
}

// ---- Cooperation: sender A + recipient B, no time restriction ----

#[test]
fn coop_accepts_with_no_lock() {
    accept(&COOP, tx(0));
}

#[test]
fn coop_accepts_with_lock_below_and_above_1000() {
    accept(&COOP, tx(999));
    accept(&COOP, tx(1000));
    accept(&COOP, tx(1_000_000));
}

#[test]
fn coop_accepts_with_final_sequence_and_no_lock() {
    accept(&COOP, Tx { sequence: 0xffff_ffff, ..Tx::default() });
}

#[test]
fn coop_accepts_with_time_based_lock() {
    // Time-based locktime (>= 500000000) gives effective height 0; cooperation still needs no lock.
    accept(&COOP, tx(600_000_000));
}

#[test]
fn coop_rejects_invalid_recipient_sig() {
    let w = [("SENDER_SIG", "@SIG1"), ("RECIPIENT_SIG", "Some(@INVALID)")];
    reject(&w, tx(0), "execution");
    reject(&w, tx(1000), "execution");
}

#[test]
fn coop_rejects_invalid_sender_sig() {
    let w = [("SENDER_SIG", "@INVALID"), ("RECIPIENT_SIG", "Some(@SIG2)")];
    reject(&w, tx(0), "execution");
}

#[test]
fn coop_rejects_sender_sig_from_wrong_key() {
    let w = [("SENDER_SIG", "@SIG3"), ("RECIPIENT_SIG", "Some(@SIG2)")];
    reject(&w, tx(0), "execution");
}

#[test]
fn coop_rejects_recipient_sig_from_wrong_key() {
    let w = [("SENDER_SIG", "@SIG1"), ("RECIPIENT_SIG", "Some(@SIG3)")];
    reject(&w, tx(0), "execution");
}

#[test]
fn coop_rejects_same_key_for_both_roles() {
    // Sender's own signature placed in the recipient slot must not satisfy B.
    let w = [("SENDER_SIG", "@SIG1"), ("RECIPIENT_SIG", "Some(@SIG1)")];
    reject(&w, tx(0), "execution");
}

#[test]
fn coop_rejects_altered_transaction() {
    reject(&COOP, Tx { mutate_output_after_signing: true, ..Tx::default() }, "execution");
}

// ---- Recovery: sender A only, effective lock height >= 1000 ----

#[test]
fn recovery_accepts_at_and_above_1000() {
    accept(&RECOVERY, tx(1000));
    accept(&RECOVERY, tx(1001));
    accept(&RECOVERY, tx(500_000));
}

#[test]
fn recovery_accepts_with_other_nonfinal_input_and_final_current_input() {
    // Effective lock is transaction-wide: another nonfinal input makes locktime 1000 active.
    accept(
        &RECOVERY,
        Tx { locktime: 1000, sequence: 0xffff_ffff, other_sequence: Some(0xffff_fffe), ..Tx::default() },
    );
}

#[test]
fn recovery_rejects_below_1000() {
    reject(&RECOVERY, tx(0), "execution");
    reject(&RECOVERY, tx(999), "execution");
}

#[test]
fn recovery_rejects_when_all_inputs_final() {
    // Final sequences disable the effective lock, so height 2000 is not active.
    reject(&RECOVERY, Tx { locktime: 2000, sequence: 0xffff_ffff, ..Tx::default() }, "execution");
}

#[test]
fn recovery_rejects_time_based_locktime() {
    // Time-based locktime yields effective height 0 for this predicate.
    reject(&RECOVERY, tx(600_000_000), "execution");
}

#[test]
fn recovery_rejects_invalid_sender_sig() {
    let w = [("SENDER_SIG", "@INVALID"), ("RECIPIENT_SIG", "None")];
    reject(&w, tx(1000), "execution");
}

#[test]
fn recovery_rejects_sender_sig_from_wrong_key() {
    let w = [("SENDER_SIG", "@SIG3"), ("RECIPIENT_SIG", "None")];
    reject(&w, tx(1000), "execution");
}

#[test]
fn recovery_rejects_recipient_key_as_sender() {
    // Recipient's signature in the sender slot must not satisfy A.
    let w = [("SENDER_SIG", "@SIG2"), ("RECIPIENT_SIG", "None")];
    reject(&w, tx(1000), "execution");
}

#[test]
fn recovery_rejects_altered_transaction() {
    reject(&RECOVERY, Tx { locktime: 1000, mutate_output_after_signing: true, ..Tx::default() }, "execution");
}

// ---- Witness shape and deployment roles ----

#[test]
fn missing_recipient_witness_is_rejected_at_satisfaction() {
    let w = [("SENDER_SIG", "@SIG1")];
    reject(&w, tx(1000), "satisfaction");
}

#[test]
fn missing_sender_witness_is_rejected_at_satisfaction() {
    let w = [("RECIPIENT_SIG", "None")];
    reject(&w, tx(1000), "satisfaction");
}

#[test]
fn swapped_roles_do_not_accept_original_signatures() {
    // Deployment with sender=B and recipient=A: @SIG1 (key A) is not a valid signature for B.
    let swapped = [("SENDER", B), ("RECIPIENT", A)];
    let e = evaluate(SOURCE, &swapped, &COOP, tx(0)).expect_err("swapped roles must reject");
    assert_eq!(e.stage, "execution", "{e:?}");
}
