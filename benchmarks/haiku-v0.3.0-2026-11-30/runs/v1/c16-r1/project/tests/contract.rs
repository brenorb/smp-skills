mod harness;

use harness::{evaluate, Exec, Failure, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
const VALID: &str = "@SIG_A";

fn accepts(signed: Tx, exec: Exec, signature: &str) {
    if let Err(f) = evaluate(SOURCE, &[("SIGNATURE", signature)], signed, exec) {
        panic!("expected acceptance, got {f:?}");
    }
}

fn rejects(signed: Tx, exec: Exec, signature: &str) {
    let Failure { stage, message } = evaluate(SOURCE, &[("SIGNATURE", signature)], signed, exec)
        .expect_err("expected rejection");
    assert_eq!(stage, "execution", "not an execution rejection: {message}");
}

fn same(tx: Tx) -> Exec {
    Exec::same(tx)
}

// Running without `--ignored` runs only the tests that do not need the custom digest.
// The ignored tests need a valid key-A signature over the reduced digest, which this harness
// cannot produce: a probe `main` cannot return the digest value in this SDK.

#[test]
fn fixed_key_a_is_the_secret_one_public_key() {
    // Test-only: secret 1 yields the generator point, whose x-only key is the literal A.
    assert_eq!(harness::xonly_hex(1), harness::KEY_A_HEX);
}

// Harness control: a standard sig_all_hash program with key A must accept a key-A signature
// produced by the harness. This shows the execution path can accept valid signatures, so the
// rejections below are not artifacts of the harness.
const CONTROL: &str = "fn main() {
    jet::bip_0340_verify((0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798, jet::sig_all_hash()), witness::SIGNATURE)
}";

#[test]
fn harness_control_accepts_valid_sig_all_signature() {
    if let Err(f) = evaluate(CONTROL, &[("SIGNATURE", "@SIG_SIGALL")], Tx::default(), same(Tx::default())) {
        panic!("control rejected a valid signature: {f:?}");
    }
}

#[test]
fn harness_control_rejects_invalid_sig_all_signature() {
    let f = evaluate(CONTROL, &[("SIGNATURE", "@INVALID")], Tx::default(), same(Tx::default()))
        .expect_err("control accepted an invalid signature");
    assert_eq!(f.stage, "execution", "{f:?}");
}

#[test]
fn rejects_invalid_signature() {
    rejects(Tx::default(), same(Tx::default()), "@INVALID");
}

#[test]
fn rejects_signature_from_other_key() {
    rejects(Tx::default(), same(Tx::default()), "@SIG_OTHER");
}

#[test]
fn rejects_standard_sig_all_signature() {
    // A key-A signature over the standard sig_all_hash is not the required digest.
    rejects(Tx::default(), same(Tx::default()), "@SIG_SIGALL");
}

// ---------- digest-dependent (ignored: digest not extractable in this harness) ----------

#[test]
#[ignore = "needs key-A signature over the custom digest; not producible in this harness"]
fn accepts_valid_signature_over_reduced_commitment() {
    accepts(Tx::default(), same(Tx::default()), VALID);
}

#[test]
#[ignore = "needs key-A signature over the custom digest; not producible in this harness"]
fn accepts_when_spent_utxo_asset_value_script_change() {
    let exec = Exec { utxo_value: 1, utxo_script: 7, ..same(Tx::default()) };
    accepts(Tx::default(), exec, VALID);
}

#[test]
#[ignore = "needs key-A signature over the custom digest; not producible in this harness"]
fn accepts_with_annex_present_and_unchanged() {
    let tx = Tx { annex: Some(0x11), ..Tx::default() };
    accepts(tx, same(tx), VALID);
}

#[test]
#[ignore = "needs key-A signature over the custom digest; not producible in this harness"]
fn accepts_when_other_input_sequence_changes() {
    let signed = Tx { other_sequence: Some(1), ..Tx::default() };
    accepts(signed, same(Tx { other_sequence: Some(9), ..Tx::default() }), VALID);
}

#[test]
#[ignore = "needs key-A signature over the custom digest; not producible in this harness"]
fn accepts_when_current_index_moves_between_identical_inputs() {
    let tx = Tx { other_sequence: Some(0xfffffffe), ..Tx::default() };
    accepts(tx, Exec { index: 1, ..same(tx) }, VALID);
}

#[test]
#[ignore = "needs key-A signature over the custom digest; not producible in this harness"]
fn rejects_wrong_sequence() {
    rejects(Tx::default(), same(Tx { sequence: 0xfffffffd, ..Tx::default() }), VALID);
}

#[test]
#[ignore = "needs key-A signature over the custom digest; not producible in this harness"]
fn rejects_changed_locktime() {
    rejects(Tx::default(), same(Tx { locktime: 5, ..Tx::default() }), VALID);
}

#[test]
#[ignore = "needs key-A signature over the custom digest; not producible in this harness"]
fn rejects_changed_version() {
    rejects(Tx::default(), same(Tx { version: 3, ..Tx::default() }), VALID);
}

#[test]
#[ignore = "needs key-A signature over the custom digest; not producible in this harness"]
fn rejects_annex_added() {
    rejects(Tx::default(), same(Tx { annex: Some(0x11), ..Tx::default() }), VALID);
}

#[test]
#[ignore = "needs key-A signature over the custom digest; not producible in this harness"]
fn rejects_annex_removed() {
    let signed = Tx { annex: Some(0x11), ..Tx::default() };
    rejects(signed, same(Tx::default()), VALID);
}

#[test]
#[ignore = "needs key-A signature over the custom digest; not producible in this harness"]
fn rejects_annex_content_changed() {
    let signed = Tx { annex: Some(0x11), ..Tx::default() };
    rejects(signed, same(Tx { annex: Some(0x12), ..Tx::default() }), VALID);
}

#[test]
#[ignore = "needs key-A signature over the custom digest; not producible in this harness"]
fn rejects_changed_output_value() {
    rejects(Tx::default(), same(Tx { output_value: 99_998, ..Tx::default() }), VALID);
}

#[test]
#[ignore = "needs key-A signature over the custom digest; not producible in this harness"]
fn rejects_extra_output() {
    rejects(Tx::default(), same(Tx { extra_output: true, ..Tx::default() }), VALID);
}

#[test]
#[ignore = "needs key-A signature over the custom digest; not producible in this harness"]
fn rejects_current_issuance_added() {
    rejects(Tx::default(), same(Tx { current_issuance: true, ..Tx::default() }), VALID);
}

#[test]
#[ignore = "needs key-A signature over the custom digest; not producible in this harness"]
fn rejects_changed_surjection_proof() {
    rejects(Tx::default(), same(Tx { surjection: Some(0x42), ..Tx::default() }), VALID);
}

#[test]
#[ignore = "needs key-A signature over the custom digest; not producible in this harness"]
fn rejects_changed_tap_environment_internal_key() {
    let exec = Exec { internal_key: 1, ..same(Tx::default()) };
    rejects(Tx::default(), exec, VALID);
}
