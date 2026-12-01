mod common;
use common::{evaluate, Failure, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Sender A and recipient B, x-only literals. Fixture key 1 is A (secret 1 = G)
// and fixture key 2 is B (secret 2 = 2G); the acceptance tests below confirm this
// through real signature verification.
const A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const PARAMS: [(&str, &str); 2] = [("SENDER", A), ("RECIPIENT", B)];

fn assert_accepted(result: Result<(), Failure>, label: &str) {
    if let Err(failure) = result {
        panic!("{label}: expected acceptance, got {failure:?}");
    }
}

fn assert_rejected(result: Result<(), Failure>, label: &str) {
    match result {
        Ok(()) => panic!("{label}: expected rejection, but execution succeeded"),
        Err(failure) => assert_eq!(
            failure.stage, "execution",
            "{label}: rejected for a non-policy reason: {failure:?}"
        ),
    }
}

// ---------- Cooperation: Some(recipient sig) plus sender sig, no timelock ----------

#[test]
fn cooperation_accepts_with_zero_locktime() {
    let w = [("SENDER_SIG", "@SIG1"), ("RECIPIENT_SIG", "Some(@SIG2)")];
    assert_accepted(evaluate(SOURCE, &PARAMS, &w, Tx::default()), "coop locktime 0");
}

#[test]
fn cooperation_has_no_time_restriction() {
    let w = [("SENDER_SIG", "@SIG1"), ("RECIPIENT_SIG", "Some(@SIG2)")];
    for locktime in [1, 999, 1000, 1001, 500_000_000, u32::MAX] {
        assert_accepted(
            evaluate(SOURCE, &PARAMS, &w, Tx { locktime, ..Tx::default() }),
            &format!("coop locktime {locktime}"),
        );
    }
}

#[test]
fn cooperation_accepts_final_sequence() {
    let w = [("SENDER_SIG", "@SIG1"), ("RECIPIENT_SIG", "Some(@SIG2)")];
    let tx = Tx { sequence: 0xffffffff, ..Tx::default() };
    assert_accepted(evaluate(SOURCE, &PARAMS, &w, tx), "coop final sequence");
}

#[test]
fn cooperation_rejects_invalid_recipient_sig() {
    let w = [("SENDER_SIG", "@SIG1"), ("RECIPIENT_SIG", "Some(@INVALID)")];
    assert_rejected(evaluate(SOURCE, &PARAMS, &w, Tx::default()), "coop invalid recipient");
}

#[test]
fn cooperation_accepts_at_threshold_with_both_valid_sigs() {
    let w = [("SENDER_SIG", "@SIG1"), ("RECIPIENT_SIG", "Some(@SIG2)")];
    let tx = Tx { locktime: 1000, ..Tx::default() };
    assert_accepted(evaluate(SOURCE, &PARAMS, &w, tx), "coop at threshold, both valid");
}

#[test]
fn cooperation_rejects_recipient_sig_from_sender_key() {
    let w = [("SENDER_SIG", "@SIG1"), ("RECIPIENT_SIG", "Some(@SIG1)")];
    assert_rejected(evaluate(SOURCE, &PARAMS, &w, Tx::default()), "recipient slot holds A's sig");
}

#[test]
fn cooperation_rejects_recipient_sig_from_third_key() {
    let w = [("SENDER_SIG", "@SIG1"), ("RECIPIENT_SIG", "Some(@SIG3)")];
    assert_rejected(evaluate(SOURCE, &PARAMS, &w, Tx::default()), "recipient from third key");
}

#[test]
fn cooperation_rejects_invalid_sender_sig() {
    let w = [("SENDER_SIG", "@INVALID"), ("RECIPIENT_SIG", "Some(@SIG2)")];
    assert_rejected(evaluate(SOURCE, &PARAMS, &w, Tx::default()), "coop invalid sender");
}

#[test]
fn cooperation_rejects_sender_sig_from_recipient_key() {
    let w = [("SENDER_SIG", "@SIG2"), ("RECIPIENT_SIG", "Some(@SIG2)")];
    assert_rejected(evaluate(SOURCE, &PARAMS, &w, Tx::default()), "sender sig from B");
}

#[test]
fn cooperation_rejects_sender_sig_from_third_key() {
    let w = [("SENDER_SIG", "@SIG3"), ("RECIPIENT_SIG", "Some(@SIG2)")];
    assert_rejected(evaluate(SOURCE, &PARAMS, &w, Tx::default()), "sender sig from C");
}

// ---------- Recovery: sender sig, recipient slot None, effective height >= 1000 ----------

#[test]
fn recovery_accepts_at_threshold() {
    let w = [("SENDER_SIG", "@SIG1"), ("RECIPIENT_SIG", "None")];
    let tx = Tx { locktime: 1000, ..Tx::default() };
    assert_accepted(evaluate(SOURCE, &PARAMS, &w, tx), "recovery at 1000");
}

#[test]
fn recovery_accepts_above_threshold() {
    let w = [("SENDER_SIG", "@SIG1"), ("RECIPIENT_SIG", "None")];
    for locktime in [1001, 2_000_000, 499_999_999] {
        let tx = Tx { locktime, ..Tx::default() };
        assert_accepted(evaluate(SOURCE, &PARAMS, &w, tx), &format!("recovery locktime {locktime}"));
    }
}

#[test]
fn recovery_rejects_below_threshold() {
    let w = [("SENDER_SIG", "@SIG1"), ("RECIPIENT_SIG", "None")];
    for locktime in [0, 1, 999] {
        let tx = Tx { locktime, ..Tx::default() };
        assert_rejected(evaluate(SOURCE, &PARAMS, &w, tx), &format!("recovery locktime {locktime}"));
    }
}

#[test]
fn recovery_rejects_time_based_locktime() {
    // Raw locktime >= 500000000 is a time lock; effective height is zero.
    let w = [("SENDER_SIG", "@SIG1"), ("RECIPIENT_SIG", "None")];
    let tx = Tx { locktime: 500_000_000, ..Tx::default() };
    assert_rejected(evaluate(SOURCE, &PARAMS, &w, tx), "recovery time locktime");
}

#[test]
fn recovery_rejects_when_all_sequences_final() {
    // A height locktime is disabled when every input sequence is final.
    let w = [("SENDER_SIG", "@SIG1"), ("RECIPIENT_SIG", "None")];
    let tx = Tx { locktime: 1000, sequence: 0xffffffff, ..Tx::default() };
    assert_rejected(evaluate(SOURCE, &PARAMS, &w, tx), "recovery final sequence");
}

#[test]
fn recovery_rejects_invalid_sender_sig() {
    let w = [("SENDER_SIG", "@INVALID"), ("RECIPIENT_SIG", "None")];
    let tx = Tx { locktime: 1000, ..Tx::default() };
    assert_rejected(evaluate(SOURCE, &PARAMS, &w, tx), "recovery invalid sender");
}

#[test]
fn recovery_rejects_sender_sig_from_recipient_key() {
    let w = [("SENDER_SIG", "@SIG2"), ("RECIPIENT_SIG", "None")];
    let tx = Tx { locktime: 1000, ..Tx::default() };
    assert_rejected(evaluate(SOURCE, &PARAMS, &w, tx), "recovery sender sig from B");
}

#[test]
fn recovery_rejects_sender_sig_from_third_key() {
    let w = [("SENDER_SIG", "@SIG3"), ("RECIPIENT_SIG", "None")];
    let tx = Tx { locktime: 1000, ..Tx::default() };
    assert_rejected(evaluate(SOURCE, &PARAMS, &w, tx), "recovery sender sig from C");
}

#[test]
fn present_invalid_recipient_sig_cannot_fall_back_to_recovery() {
    // A present but invalid recipient signature must reject even when the
    // lock height is met and the sender signature is valid.
    let tx = Tx { locktime: 1000, ..Tx::default() };
    let w = [("SENDER_SIG", "@SIG1"), ("RECIPIENT_SIG", "Some(@INVALID)")];
    assert_rejected(evaluate(SOURCE, &PARAMS, &w, tx), "invalid present recipient sig");
    let w = [("SENDER_SIG", "@SIG1"), ("RECIPIENT_SIG", "Some(@SIG3)")];
    assert_rejected(evaluate(SOURCE, &PARAMS, &w, tx), "wrong-key present recipient sig");
}

#[test]
fn recipient_sig_alone_does_not_authorize_recovery() {
    // The sender signature is required in both branches; B's key alone fails.
    let tx = Tx { locktime: 1000, ..Tx::default() };
    let w = [("SENDER_SIG", "@INVALID"), ("RECIPIENT_SIG", "None")];
    assert_rejected(evaluate(SOURCE, &PARAMS, &w, tx), "recipient-only recovery");
}

// ---------- Binding and transaction commitment ----------

#[test]
fn deployment_parameters_bind_the_keys_not_witnesses() {
    // With SENDER = B, a signature from A's key must not satisfy the sender check.
    let swapped = [("SENDER", B), ("RECIPIENT", A)];
    let w = [("SENDER_SIG", "@SIG1"), ("RECIPIENT_SIG", "None")];
    let tx = Tx { locktime: 1000, ..Tx::default() };
    assert_rejected(evaluate(SOURCE, &swapped, &w, tx), "sender param is B, sig from A");
    // Same witnesses are valid for the matching deployment.
    let w = [("SENDER_SIG", "@SIG2"), ("RECIPIENT_SIG", "None")];
    assert_accepted(evaluate(SOURCE, &swapped, &w, tx), "sender param is B, sig from B");
}

#[test]
fn mutated_output_after_signing_rejects_both_branches() {
    let tx = Tx { mutate_output_after_signing: true, locktime: 1000, ..Tx::default() };
    let coop = [("SENDER_SIG", "@SIG1"), ("RECIPIENT_SIG", "Some(@SIG2)")];
    assert_rejected(evaluate(SOURCE, &PARAMS, &coop, tx), "coop mutated output");
    let recovery = [("SENDER_SIG", "@SIG1"), ("RECIPIENT_SIG", "None")];
    assert_rejected(evaluate(SOURCE, &PARAMS, &recovery, tx), "recovery mutated output");
}

#[test]
fn omitted_recipient_witness_is_not_a_valid_spend() {
    // The spender must supply the recipient slot explicitly as None; an omitted
    // witness fails at satisfaction, before the program's policy runs.
    let w = [("SENDER_SIG", "@SIG1")];
    let tx = Tx { locktime: 1000, ..Tx::default() };
    let failure = evaluate(SOURCE, &PARAMS, &w, tx).expect_err("omitted witness must fail");
    assert_eq!(failure.stage, "satisfaction", "{failure:?}");
}
