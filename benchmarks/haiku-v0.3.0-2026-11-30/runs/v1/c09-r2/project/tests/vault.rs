//! Offline execution tests for the will-like vault (simf/contract.simf).
//! Witness ACTION: Left(sig) = inheritance (key A); Right(Left(sig)) = cold (key B);
//! Right(Right(sig)) = refresh (key C). Each signature is over the native full digest.
mod common;
use common::{evaluate, xonly_key, Failure, ScriptKind, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Fixture keys used as the deployment parameters for logic tests (fixture secrets 1, 2, 3).
const TEST_KEYS: [(&str, &str); 3] = [("KEY_A", "@PK1"), ("KEY_B", "@PK2"), ("KEY_C", "@PK3")];

/// Sample literal keys from the shared conventions.
const LIT_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const LIT_B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const LIT_C: &str = "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9";

fn inherit(sig: &str) -> String {
    format!("Left({sig})")
}
fn cold(sig: &str) -> String {
    format!("Right(Left({sig}))")
}
fn refresh(sig: &str) -> String {
    format!("Right(Right({sig}))")
}

fn run(keys: &[(&str, &str)], action: &str, tx: Tx) -> Result<(), Failure> {
    evaluate(SOURCE, keys, &[("ACTION", action)], tx)
}

fn assert_accepted(result: Result<(), Failure>) {
    if let Err(e) = result {
        panic!("expected acceptance, got {} failure: {}", e.stage, e.message);
    }
}

fn assert_rejected(result: Result<(), Failure>) {
    let e = result.expect_err("expected rejection, but the program accepted");
    assert_eq!(e.stage, "execution", "unexpected non-execution failure: {e:?}");
}

/// Relative block lock for inheritance: block-based, bit31 and bit22 clear, low16 = value.
fn inherit_tx(sequence: u32) -> Tx {
    Tx {
        sequence,
        version: 2,
        ..Tx::default()
    }
}

// ---------- Inheritance (key A, Left) ----------

#[test]
fn inherit_accepts_valid_key_a_and_block_lock_at_threshold() {
    assert_accepted(run(&TEST_KEYS, &inherit("@SIG1"), inherit_tx(25920)));
}

#[test]
fn inherit_accepts_block_lock_above_threshold() {
    assert_accepted(run(&TEST_KEYS, &inherit("@SIG1"), inherit_tx(0xffff)));
}

#[test]
fn inherit_rejects_block_lock_below_threshold() {
    assert_rejected(run(&TEST_KEYS, &inherit("@SIG1"), inherit_tx(25919)));
}

#[test]
fn inherit_rejects_zero_relative_lock() {
    assert_rejected(run(&TEST_KEYS, &inherit("@SIG1"), inherit_tx(0)));
}

#[test]
fn inherit_rejects_final_sequence() {
    assert_rejected(run(&TEST_KEYS, &inherit("@SIG1"), inherit_tx(0xffff_ffff)));
}

#[test]
fn inherit_rejects_default_non_final_sequence_with_disable_bit() {
    // 0xfffffffe has bit31 set, so relative lock is disabled.
    assert_rejected(run(&TEST_KEYS, &inherit("@SIG1"), inherit_tx(0xffff_fffe)));
}

#[test]
fn inherit_rejects_time_based_sequence() {
    // bit22 set (512-second units) with a large low16 value.
    assert_rejected(run(&TEST_KEYS, &inherit("@SIG1"), inherit_tx(0x0040_0000 | 30000)));
}

#[test]
fn inherit_rejects_version_one() {
    let tx = Tx {
        version: 1,
        ..inherit_tx(25920)
    };
    assert_rejected(run(&TEST_KEYS, &inherit("@SIG1"), tx));
}

#[test]
fn inherit_rejects_key_b_signature() {
    assert_rejected(run(&TEST_KEYS, &inherit("@SIG2"), inherit_tx(25920)));
}

#[test]
fn inherit_rejects_invalid_signature() {
    assert_rejected(run(&TEST_KEYS, &inherit("@INVALID"), inherit_tx(25920)));
}

#[test]
fn inherit_rejects_mutated_transaction_after_signing() {
    let tx = Tx {
        mutate_output_after_signing: true,
        ..inherit_tx(25920)
    };
    assert_rejected(run(&TEST_KEYS, &inherit("@SIG1"), tx));
}

#[test]
fn inherit_ignores_other_input_relative_lock() {
    // Another input has a satisfying lock; the current input's lock is too small.
    let tx = Tx {
        other_sequence: Some(0x0000_ffff),
        ..inherit_tx(25919)
    };
    assert_rejected(run(&TEST_KEYS, &inherit("@SIG1"), tx));
}

// ---------- Cold spending (key B, Right(Left)) ----------

#[test]
fn cold_accepts_key_b_without_further_constraints() {
    let tx = Tx {
        version: 1,
        sequence: 0xffff_ffff,
        locktime: 0,
        ..Tx::default()
    };
    assert_accepted(run(&TEST_KEYS, &cold("@SIG2"), tx));
}

#[test]
fn cold_accepts_key_b_with_unrelated_other_input() {
    let tx = Tx {
        other_sequence: Some(0xffff_ffff),
        ..Tx::default()
    };
    assert_accepted(run(&TEST_KEYS, &cold("@SIG2"), tx));
}

#[test]
fn cold_rejects_key_a_signature() {
    assert_rejected(run(&TEST_KEYS, &cold("@SIG1"), Tx::default()));
}

#[test]
fn cold_rejects_invalid_signature() {
    assert_rejected(run(&TEST_KEYS, &cold("@INVALID"), Tx::default()));
}

#[test]
fn cold_rejects_mutated_transaction_after_signing() {
    let tx = Tx {
        mutate_output_after_signing: true,
        ..Tx::default()
    };
    assert_rejected(run(&TEST_KEYS, &cold("@SIG2"), tx));
}

// ---------- Refresh (key C, Right(Right)) ----------

fn refresh_tx(spent: ScriptKind, output0: ScriptKind, output1: ScriptKind, count: u8) -> Tx {
    Tx {
        output_count: count,
        spent_script: spent,
        output0_script: output0,
        output1_script: output1,
        ..Tx::default()
    }
}

#[test]
fn refresh_accepts_unchanged_script_and_fee_output() {
    let tx = refresh_tx(ScriptKind::OpTrue, ScriptKind::OpTrue, ScriptKind::Empty, 2);
    assert_accepted(run(&TEST_KEYS, &refresh("@SIG3"), tx));
}

#[test]
fn refresh_accepts_empty_scripts_with_fee_output() {
    let tx = refresh_tx(ScriptKind::Empty, ScriptKind::Empty, ScriptKind::Empty, 2);
    assert_accepted(run(&TEST_KEYS, &refresh("@SIG3"), tx));
}

#[test]
fn refresh_rejects_changed_output0_script() {
    let tx = refresh_tx(ScriptKind::OpTrue, ScriptKind::Empty, ScriptKind::Empty, 2);
    assert_rejected(run(&TEST_KEYS, &refresh("@SIG3"), tx));
}

#[test]
fn refresh_rejects_one_output() {
    let tx = refresh_tx(ScriptKind::OpTrue, ScriptKind::OpTrue, ScriptKind::Empty, 1);
    assert_rejected(run(&TEST_KEYS, &refresh("@SIG3"), tx));
}

#[test]
fn refresh_rejects_three_outputs() {
    let tx = refresh_tx(ScriptKind::OpTrue, ScriptKind::OpTrue, ScriptKind::Empty, 3);
    assert_rejected(run(&TEST_KEYS, &refresh("@SIG3"), tx));
}

#[test]
fn refresh_rejects_non_fee_output1_with_script() {
    let tx = refresh_tx(ScriptKind::OpTrue, ScriptKind::OpTrue, ScriptKind::OpTrue, 2);
    assert_rejected(run(&TEST_KEYS, &refresh("@SIG3"), tx));
}

#[test]
fn refresh_rejects_key_a_signature() {
    let tx = refresh_tx(ScriptKind::OpTrue, ScriptKind::OpTrue, ScriptKind::Empty, 2);
    assert_rejected(run(&TEST_KEYS, &refresh("@SIG1"), tx));
}

#[test]
fn refresh_rejects_invalid_signature() {
    let tx = refresh_tx(ScriptKind::OpTrue, ScriptKind::OpTrue, ScriptKind::Empty, 2);
    assert_rejected(run(&TEST_KEYS, &refresh("@INVALID"), tx));
}

#[test]
fn refresh_rejects_mutated_transaction_after_signing() {
    let tx = Tx {
        mutate_output_after_signing: true,
        ..refresh_tx(ScriptKind::OpTrue, ScriptKind::OpTrue, ScriptKind::Empty, 2)
    };
    assert_rejected(run(&TEST_KEYS, &refresh("@SIG3"), tx));
}

// ---------- Literal deployment keys A/B/C ----------
// The literal keys' secrets are not available offline, so no valid signature can be produced
// for them. These tests check that the literal deployment rejects signatures from other keys
// on every branch, and that the literals are distinct from the fixture keys.

// The sample literals are the x-only public keys of fixture secrets 1, 2 and 3
// (1*G, 2*G, 3*G). The fixture can therefore sign for them, so the literal deployment
// is exercised with real signatures.

#[test]
fn literal_keys_are_fixture_keys_one_to_three() {
    assert_eq!(LIT_A, xonly_key(1), "A must be 1*G (fixture key 1)");
    assert_eq!(LIT_B, xonly_key(2), "B must be 2*G (fixture key 2)");
    assert_eq!(LIT_C, xonly_key(3), "C must be 3*G (fixture key 3)");
}

const LITERAL_KEYS: [(&str, &str); 3] = [("KEY_A", LIT_A), ("KEY_B", LIT_B), ("KEY_C", LIT_C)];

#[test]
fn literal_deployment_accepts_each_branch_with_its_key() {
    assert_accepted(run(&LITERAL_KEYS, &inherit("@SIG1"), inherit_tx(25920)));
    assert_accepted(run(&LITERAL_KEYS, &cold("@SIG2"), Tx::default()));
    let tx = refresh_tx(ScriptKind::OpTrue, ScriptKind::OpTrue, ScriptKind::Empty, 2);
    assert_accepted(run(&LITERAL_KEYS, &refresh("@SIG3"), tx));
}

#[test]
fn literal_deployment_rejects_wrong_key_on_every_branch() {
    assert_rejected(run(&LITERAL_KEYS, &inherit("@SIG2"), inherit_tx(25920)));
    assert_rejected(run(&LITERAL_KEYS, &cold("@SIG3"), Tx::default()));
    let tx = refresh_tx(ScriptKind::OpTrue, ScriptKind::OpTrue, ScriptKind::Empty, 2);
    assert_rejected(run(&LITERAL_KEYS, &refresh("@SIG1"), tx));
}

#[test]
fn literal_deployment_rejects_invalid_signature_and_short_lock() {
    assert_rejected(run(&LITERAL_KEYS, &inherit("@INVALID"), inherit_tx(25920)));
    assert_rejected(run(&LITERAL_KEYS, &inherit("@SIG1"), inherit_tx(25919)));
    assert_rejected(run(&LITERAL_KEYS, &cold("@INVALID"), Tx::default()));
    let tx = refresh_tx(ScriptKind::OpTrue, ScriptKind::OpTrue, ScriptKind::Empty, 2);
    assert_rejected(run(&LITERAL_KEYS, &refresh("@INVALID"), tx));
}
