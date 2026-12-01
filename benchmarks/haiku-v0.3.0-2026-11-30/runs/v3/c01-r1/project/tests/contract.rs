mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Sample key A, deployed as PUBLIC_KEY. The fixture's test key 1 is the generator point,
/// whose x-only key is A; `@SIG1` signs with that key.
const KEY_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
/// Sample key B, used only to show that a different deployment key does not authorize.
const KEY_B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

/// The deployment instance: PUBLIC_KEY = A, witness SIGNATURE supplied by the spender.
fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).param("PUBLIC_KEY", KEY_A).witness("SIGNATURE", "@SIG1")
}

// ---- Fixture self-check: the test key that signs as @SIG1 is key A. ----

#[test]
fn test_key_1_is_key_a() {
    assert_eq!(format!("0x{}", common::pubkey(1).trim_start_matches("0x")), KEY_A);
}

// ---- Acceptance: A's signature over the executing transaction's sig_all_hash. ----

#[test]
fn key_a_signature_accepts_default_transaction() {
    spend().accepts();
}

#[test]
fn key_a_signature_accepts_with_any_locktime() {
    spend().tx(Tx::locktime(0)).accepts();
    spend().tx(Tx::locktime(5)).accepts();
    spend().tx(Tx::locktime(500_000_000)).accepts();
    spend().tx(Tx::locktime(u32::MAX)).accepts();
}

#[test]
fn key_a_signature_accepts_with_final_and_nonfinal_sequences() {
    spend().tx(Tx::sequence(0)).accepts();
    spend().tx(Tx::sequence(0xffff_ffff)).accepts();
    spend().tx(Tx::sequence(0xffff_fffe)).accepts();
}

#[test]
fn key_a_signature_accepts_with_other_version() {
    spend().tx(Tx { version: 1, ..Default::default() }).accepts();
    spend().tx(Tx { version: 3, ..Default::default() }).accepts();
}

#[test]
fn key_a_signature_accepts_with_different_outputs_and_inputs() {
    // The signature is produced over whatever transaction executes, so any shape is accepted
    // when A signs that exact transaction. The contract adds no output or input restriction.
    let many_outputs = Tx {
        outputs: vec![Output::default(), Output { amount: 500, ..Default::default() }, Output::fee(500)],
        ..Default::default()
    };
    spend().tx(many_outputs).accepts();
    let two_inputs = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    spend().tx(two_inputs).accepts();
}

// ---- Rejection: wrong signer, invalid bytes, wrong key. ----

#[test]
fn signature_from_another_key_rejects() {
    spend().witness("SIGNATURE", "@SIG2").rejects();
}

#[test]
fn invalid_signature_rejects() {
    spend().witness("SIGNATURE", "@INVALID").rejects();
}

#[test]
fn key_a_signature_does_not_authorize_other_deployment_key() {
    // Same witness, different deployment parameter: must reject.
    Spend::new(SOURCE).param("PUBLIC_KEY", KEY_B).witness("SIGNATURE", "@SIG1").rejects();
}

#[test]
fn missing_witness_stops_at_satisfaction() {
    let failure = Spend::new(SOURCE).param("PUBLIC_KEY", KEY_A).run().expect_err("no witness");
    assert_eq!(failure.stage, "satisfaction", "unexpected failure: {failure:?}");
}

// ---- Rejection: the signature commits to every transaction field it covers. ----

#[test]
fn signature_over_outputs_rejects_changed_output_amount() {
    let changed = Tx { outputs: vec![Output { amount: 98_000, ..Default::default() }, Output::fee(2_000)], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn signature_over_outputs_rejects_changed_output_script() {
    let changed = Tx { outputs: vec![Output { script: vec![0x53], ..Default::default() }, Output::fee(1_000)], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn signature_over_outputs_rejects_extra_output() {
    let changed = Tx { outputs: vec![Output::default(), Output::fee(500), Output::fee(500)], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn signature_over_inputs_rejects_extra_input() {
    let more = Tx { inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(more).rejects();
}

#[test]
fn signature_over_input_amount_rejects_changed_utxo_amount() {
    let changed = Tx { inputs: vec![Input { amount: 100_001, ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn signature_over_locktime_rejects_changed_locktime() {
    spend().signed_tx(Tx::default()).tx(Tx::locktime(5)).rejects();
}

#[test]
fn signature_over_sequence_rejects_changed_sequence() {
    spend().signed_tx(Tx::default()).tx(Tx::sequence(0)).rejects();
}

#[test]
fn signature_over_version_rejects_changed_version() {
    spend().signed_tx(Tx::default()).tx(Tx { version: 1, ..Default::default() }).rejects();
}

#[test]
fn signature_over_default_transaction_accepts_identical_transaction() {
    spend().signed_tx(Tx::default()).tx(Tx::default()).accepts();
}
