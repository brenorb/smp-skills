mod common;
use common::{Env, Input, Spend, Tx, pubkey, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Key A is test key 1 (the generator point); B is test key 2.
const KEY_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const KEY_B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

/// The message the contract must verify, computed independently from the transaction fields and
/// native jets: H(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || BE32(i)).
/// `base` supplies G, V and L; the environment supplies E, the input hashes and i.
fn expected_digest(base: &Tx, env: &Env) -> [u8; 32] {
    let mut preimage = Vec::new();
    preimage.extend(base.genesis);
    preimage.extend(base.genesis);
    preimage.extend(base.version.to_be_bytes());
    preimage.extend(base.locktime.to_be_bytes());
    preimage.extend(env.jet("tap_env_hash"));
    preimage.extend(env.jet("inputs_hash"));
    preimage.extend(env.jet("input_utxos_hash"));
    preimage.extend(env.jet("current_index"));
    sha256(&preimage)
}

/// Key A signs the digest of `base`. The signatures commit to `base`; the executed transaction is
/// `base` unless a test replaces it with `.tx(...)`.
fn signed_over(base: &Tx) -> Spend<'static> {
    let signed = base.clone();
    Spend::new(SOURCE)
        .witness("AUTH_SIG", "@MSG1")
        .signed_tx(base.clone())
        .tx(base.clone())
        .message(move |env| expected_digest(&signed, env))
}

fn two_inputs(index: usize) -> Tx {
    Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        index,
        ..Default::default()
    }
}

// ---- Test-key sanity ----

#[test]
fn test_key_1_is_key_a() {
    assert_eq!(pubkey(1), KEY_A);
    assert_eq!(pubkey(2), KEY_B);
}

// ---- Acceptance ----

#[test]
fn key_a_signature_over_digest_accepts() {
    signed_over(&Tx::default()).accepts();
}

#[test]
fn accepts_with_nonzero_genesis_version_and_raw_locktime() {
    let base = Tx { genesis: [0x33; 32], version: 3, locktime: 500_000_123, ..Default::default() };
    signed_over(&base).accepts();
    // Height-range locktime, with a final sequence (no effective lock): the raw value is still signed.
    let height = Tx { locktime: 1234, inputs: vec![Input { sequence: 0xffff_ffff, ..Default::default() }], ..Default::default() };
    signed_over(&height).accepts();
}

#[test]
fn accepts_second_input_at_its_own_index() {
    signed_over(&two_inputs(1)).accepts();
    signed_over(&two_inputs(0)).accepts();
}

#[test]
fn output_changes_do_not_invalidate_signature() {
    let base = Tx::default();
    // Extra output, changed amount, changed script, removed outputs: none are committed.
    let extra = Tx { outputs: vec![common::Output::default(), common::Output::fee(1_000), common::Output { amount: 1, script: vec![0x53], ..Default::default() }], ..Default::default() };
    signed_over(&base).tx(extra).accepts();
    let changed_amount = Tx { outputs: vec![common::Output { amount: 98_000, ..Default::default() }, common::Output::fee(2_000)], ..Default::default() };
    signed_over(&base).tx(changed_amount).accepts();
    let no_outputs = Tx { outputs: vec![], ..Default::default() };
    signed_over(&base).tx(no_outputs).accepts();
}

#[test]
fn outputs_of_other_inputs_changes_are_not_checked_by_signature_but_inputs_are() {
    // Changing only the output set of a multi-input transaction keeps the signature valid.
    let base = two_inputs(0);
    let mut changed = base.clone();
    changed.outputs = vec![common::Output { amount: 5, ..Default::default() }];
    signed_over(&base).tx(changed).accepts();
}

// ---- Rejection: keys and signatures ----

#[test]
fn key_b_cannot_authorize() {
    signed_over(&Tx::default()).witness("AUTH_SIG", "@MSG2").rejects();
}

#[test]
fn invalid_signature_rejects() {
    signed_over(&Tx::default()).witness("AUTH_SIG", "@INVALID").rejects();
}

#[test]
fn signature_over_sig_all_hash_rejects() {
    // A valid key-A signature, but over the native sig_all_hash instead of the authorization digest.
    Spend::new(SOURCE).witness("AUTH_SIG", "@SIG1").rejects();
}

#[test]
fn signature_for_another_index_rejects() {
    // Signed for index 0, executed at index 1.
    signed_over(&two_inputs(0)).tx(two_inputs(1)).rejects();
}

#[test]
fn missing_witness_stops_at_satisfaction() {
    let error = Spend::new(SOURCE).run().expect_err("a missing AUTH_SIG must not succeed");
    assert_eq!(error.stage, "satisfaction", "unexpected failure: {}", error.message);
}

// ---- Rejection: each committed field ----

#[test]
fn genesis_change_rejects() {
    let signed = Tx { genesis: [1; 32], ..Default::default() };
    let executed = Tx { genesis: [2; 32], ..Default::default() };
    signed_over(&signed).tx(executed).rejects();
}

#[test]
fn version_change_rejects() {
    let signed = Tx::default();
    let executed = Tx { version: 1, ..Default::default() };
    signed_over(&signed).tx(executed).rejects();
}

#[test]
fn raw_locktime_change_rejects() {
    let signed = Tx::default();
    let executed = Tx { locktime: 1, ..Default::default() };
    signed_over(&signed).tx(executed).rejects();
}

#[test]
fn internal_key_change_rejects_because_tap_env_changes() {
    let executed = Tx { internal_key: KEY_B.trim_start_matches("0x"), ..Default::default() };
    signed_over(&Tx::default()).tx(executed).rejects();
}

#[test]
fn executing_input_sequence_change_rejects() {
    let executed = Tx { inputs: vec![Input { sequence: 0xffff_ffff, ..Default::default() }], ..Default::default() };
    signed_over(&Tx::default()).tx(executed).rejects();
}

#[test]
fn other_input_sequence_change_rejects() {
    let mut executed = two_inputs(0);
    executed.inputs[1].sequence = 5;
    signed_over(&two_inputs(0)).tx(executed).rejects();
}

#[test]
fn other_input_outpoint_change_rejects() {
    let mut executed = two_inputs(0);
    executed.inputs[1].txid = [7; 32];
    signed_over(&two_inputs(0)).tx(executed).rejects();
}

#[test]
fn added_input_rejects() {
    signed_over(&Tx::default()).tx(two_inputs(0)).rejects();
}

#[test]
fn other_input_utxo_amount_change_rejects() {
    let mut executed = two_inputs(0);
    executed.inputs[1].amount = 1;
    signed_over(&two_inputs(0)).tx(executed).rejects();
}

#[test]
fn executing_input_utxo_script_change_rejects() {
    let executed = Tx { inputs: vec![Input { script: vec![0x52], ..Default::default() }], ..Default::default() };
    signed_over(&Tx::default()).tx(executed).rejects();
}

#[test]
fn executing_input_annex_change_rejects() {
    let executed = Tx { inputs: vec![Input { annex: Some(vec![1, 2, 3]), ..Default::default() }], ..Default::default() };
    signed_over(&Tx::default()).tx(executed).rejects();
}
