mod common;
use common::{Env, Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::elements::{SurjectionProof, Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Independent digest from native jets of the signed environment.
/// H(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || output_hash(i) || BE32(i))
fn digest(env: &Env) -> [u8; 32] {
    let g = env.jet("genesis_block_hash");
    let i_bytes = env.jet("current_index");
    let i = u32::from_be_bytes(i_bytes.clone().try_into().unwrap());
    let mut b = Vec::new();
    b.extend(&g);
    b.extend(&g);
    b.extend(env.jet("version"));
    b.extend(env.jet("lock_time"));
    b.extend(env.jet("tap_env_hash"));
    b.extend(env.jet("inputs_hash"));
    b.extend(env.jet("input_utxos_hash"));
    // Missing output: use zeros so a signature can still be produced; the contract must reject.
    b.extend(env.jet_at("output_hash", i).unwrap_or(vec![0; 32]));
    b.extend(&i_bytes);
    assert_eq!(b.len(), 32 * 2 + 4 + 4 + 32 * 4 + 4);
    sha256(&b)
}

fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("SIG", "@MSG1").message(digest)
}

fn two_inputs() -> Vec<Input> {
    vec![Input::default(), Input { txid: [9; 32], ..Default::default() }]
}

#[test]
fn key_a_is_test_key_1() {
    assert_eq!(common::pubkey(1).trim_start_matches("0x"), "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
}

#[test]
fn key_a_signature_accepts() {
    spend().accepts();
    spend().tx(Tx { locktime: 700_000_000, version: 1, ..Default::default() }).accepts();
    // Executing at input 1 with output 1 (the fee output) present.
    spend().tx(Tx { inputs: two_inputs(), index: 1, ..Default::default() }).accepts();
}

#[test]
fn wrong_signatures_reject() {
    spend().witness("SIG", "@MSG2").rejects();
    spend().witness("SIG", "@INVALID").rejects();
    // A sig_all_hash signature is not a signature over the custom digest.
    spend().witness("SIG", "@SIG1").rejects();
}

#[test]
fn missing_witness_fails() {
    let failure = Spend::new(SOURCE).run().expect_err("missing witness must fail");
    println!("missing witness stage: {}", failure.stage);
}

#[test]
fn output_at_current_index_required() {
    // Three inputs, two outputs, executing input 2: output 2 does not exist.
    let tx = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }, Input { txid: [8; 32], ..Default::default() }],
        index: 2,
        ..Default::default()
    };
    spend().tx(tx).rejects();
}

fn signed_then(changed: Tx) {
    spend().signed_tx(Tx::default()).tx(changed.clone()).rejects();
    spend().tx(changed).accepts();
}

#[test]
fn commits_version_locktime_genesis_tapenv() {
    signed_then(Tx { version: 3, ..Default::default() });
    signed_then(Tx { locktime: 5, ..Default::default() });
    // Raw lock time is committed even when all sequences are final (effective lock zero).
    signed_then(Tx { locktime: 5, ..Tx::sequence(0xffff_ffff) });
    signed_then(Tx { genesis: [7; 32], ..Default::default() });
    signed_then(Tx { internal_key: "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5", ..Default::default() });
}

#[test]
fn commits_all_inputs() {
    signed_then(Tx { inputs: two_inputs(), ..Default::default() });
    signed_then(Tx::sequence(0));
    signed_then(Tx { inputs: vec![Input { txid: [3; 32], ..Default::default() }], ..Default::default() });
    signed_then(Tx { inputs: vec![Input { vout: 1, ..Default::default() }], ..Default::default() });
    signed_then(Tx { inputs: vec![Input { annex: Some(vec![0x50, 1]), ..Default::default() }], ..Default::default() });
    // Another input's spent UTXO (asset/value and script).
    let base = Tx { inputs: two_inputs(), ..Default::default() };
    let other_amount = Tx { inputs: vec![Input::default(), Input { txid: [9; 32], amount: 5, ..Default::default() }], ..Default::default() };
    spend().signed_tx(base.clone()).tx(other_amount.clone()).rejects();
    spend().tx(other_amount).accepts();
    let other_script = Tx { inputs: vec![Input::default(), Input { txid: [9; 32], script: vec![0x53], ..Default::default() }], ..Default::default() };
    spend().signed_tx(base).tx(other_script).rejects();
    signed_then(Tx { inputs: vec![Input { amount: 100_001, ..Default::default() }], ..Default::default() });
    signed_then(Tx { inputs: vec![Input { asset: [2; 32], ..Default::default() }], ..Default::default() });
}

#[test]
fn commits_indexed_output() {
    signed_then(Tx { outputs: vec![Output { amount: 98_000, ..Default::default() }, Output::fee(1_000)], ..Default::default() });
    signed_then(Tx { outputs: vec![Output { script: vec![0x53], ..Default::default() }, Output::fee(1_000)], ..Default::default() });
    signed_then(Tx { outputs: vec![Output { asset: [2; 32], ..Default::default() }, Output::fee(1_000)], ..Default::default() });
}

#[test]
fn commits_current_index() {
    // Identical outputs 0 and 1, two inputs: only BE32(i) and output_hash(i) index differ.
    let outputs = vec![Output { amount: 49_000, ..Default::default() }, Output { amount: 49_000, ..Default::default() }, Output::fee(2_000)];
    let at0 = Tx { inputs: two_inputs(), outputs: outputs.clone(), index: 0, ..Default::default() };
    let at1 = Tx { inputs: two_inputs(), outputs, index: 1, ..Default::default() };
    spend().signed_tx(at0.clone()).tx(at1.clone()).rejects();
    spend().tx(at1).accepts();
    spend().tx(at0).accepts();
}

#[test]
fn other_outputs_not_committed() {
    // Executing input 0: output 1 is free to change, and extra outputs may be added.
    let changed = Tx { outputs: vec![Output::default(), Output::fee(500), Output { amount: 500, script: vec![0x54], ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(changed).accepts();
    let changed_fee = Tx { outputs: vec![Output::default(), Output::fee(2_000)], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(changed_fee).accepts();
}

#[test]
fn issuance_not_committed() {
    let with_issuance = Tx { inputs: vec![Input { issuance: Some(5), ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(with_issuance.clone()).accepts();
    spend().tx(with_issuance).accepts();
}

const X: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
fn point(prefix: &str) -> Vec<u8> {
    hex::decode(format!("{prefix}{X}")).unwrap()
}
fn conf_asset(tx: &mut Transaction, _u: &mut Vec<ElementsUtxo>) {
    tx.output[0].asset = confidential::Asset::from_commitment(&point("0a")).unwrap();
    let proof = [vec![1, 0, 1], vec![0x11; 64]].concat();
    tx.output[0].witness.surjection_proof = SurjectionProof::from_slice(&proof).unwrap();
}
fn conf_asset_other_proof(tx: &mut Transaction, _u: &mut Vec<ElementsUtxo>) {
    tx.output[0].asset = confidential::Asset::from_commitment(&point("0a")).unwrap();
    let proof = [vec![1, 0, 1], vec![0x22; 64]].concat();
    tx.output[0].witness.surjection_proof = SurjectionProof::from_slice(&proof).unwrap();
}
fn with_nonce(tx: &mut Transaction, _u: &mut Vec<ElementsUtxo>) {
    tx.output[0].nonce = confidential::Nonce::from_commitment(&point("02")).unwrap();
}
fn conf_value(tx: &mut Transaction, _u: &mut Vec<ElementsUtxo>) {
    tx.output[0].value = confidential::Value::from_commitment(&point("08")).unwrap();
}
fn conf_value_rangeproof(tx: &mut Transaction, _u: &mut Vec<ElementsUtxo>) {
    tx.output[0].value = confidential::Value::from_commitment(&point("08")).unwrap();
    // Format-valid candidates (only parsing matters; proofs are not verified here).
    let candidates: Vec<Vec<u8>> = vec![
        [vec![0x40, 0x00], vec![0x33; 96]].concat(),
        [vec![0x20], vec![0; 8]].concat(),
        [vec![0x40, 0x00], vec![0x33; 200]].concat(),
        vec![0x00],
    ];
    let proof = candidates
        .iter()
        .find_map(|p| simplex::simplicityhl::elements::RangeProof::from_slice(p).ok())
        .expect("no range proof candidate parsed");
    tx.output[0].witness.rangeproof = proof;
}

#[test]
fn surjection_proof_not_committed() {
    let a = Tx { edit: Some(conf_asset), ..Default::default() };
    let b = Tx { edit: Some(conf_asset_other_proof), ..Default::default() };
    spend().signed_tx(a.clone()).tx(b.clone()).accepts();
    spend().tx(b).accepts();
    // Switching the asset to confidential is committed.
    spend().signed_tx(Tx::default()).tx(a).rejects();
}

#[test]
fn nonce_and_range_proof_committed() {
    signed_then(Tx { edit: Some(with_nonce), ..Default::default() });
    let a = Tx { edit: Some(conf_value), ..Default::default() };
    let b = Tx { edit: Some(conf_value_rangeproof), ..Default::default() };
    spend().signed_tx(a).tx(b.clone()).rejects();
    spend().tx(b).accepts();
}
