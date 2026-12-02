mod common;
use common::{Env, Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::elements::{SurjectionProof, Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");

fn digest(env: &Env) -> [u8; 32] {
    let g = env.jet("genesis_block_hash");
    let mut b = g.clone();
    b.extend(g);
    b.extend(env.jet("version"));
    b.extend(env.jet("lock_time"));
    b.extend(env.jet("tap_env_hash"));
    b.extend(env.jet("inputs_hash"));
    b.extend(env.jet("input_utxos_hash"));
    let i = env.jet("current_index");
    let idx = u32::from_be_bytes(i.clone().try_into().unwrap());
    // a missing indexed output has no valid message; return a dummy so the contract itself rejects
    b.extend(env.jet_at("output_hash", idx).unwrap_or_else(|| vec![0; 32]));
    b.extend(i);
    sha256(&b)
}

fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("SIG", "@MSG1").message(digest)
}

fn three_outputs() -> Vec<Output> {
    vec![
        Output { amount: 40_000, ..Default::default() },
        Output { amount: 30_000, script: vec![0x53], ..Default::default() },
        Output { amount: 29_000, script: vec![0x54], ..Default::default() },
        Output::fee(1000),
    ]
}

fn two_inputs() -> Vec<Input> {
    vec![Input::default(), Input { txid: [9; 32], ..Default::default() }]
}

fn point(prefix: &str) -> Vec<u8> {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    hex::decode(format!("{prefix}{x}")).unwrap()
}

fn nonce0(tx: &mut Transaction, _u: &mut Vec<ElementsUtxo>) {
    tx.output[0].nonce = confidential::Nonce::from_commitment(&point("02")).unwrap();
}

fn conf_value0(tx: &mut Transaction, _u: &mut Vec<ElementsUtxo>) {
    tx.output[0].value = confidential::Value::from_commitment(&point("08")).unwrap();
}

fn surj1(tx: &mut Transaction, _u: &mut Vec<ElementsUtxo>) {
    tx.output[1].asset = confidential::Asset::from_commitment(&point("0a")).unwrap();
    let proof = [vec![1, 0, 1], vec![0x11; 64]].concat();
    tx.output[1].witness.surjection_proof = SurjectionProof::from_slice(&proof).unwrap();
}

fn surj1_other(tx: &mut Transaction, u: &mut Vec<ElementsUtxo>) {
    surj1(tx, u);
    let proof = [vec![1, 0, 1], vec![0x22; 64]].concat();
    tx.output[1].witness.surjection_proof = SurjectionProof::from_slice(&proof).unwrap();
}

#[test]
fn accepts_default() {
    spend().accepts();
}

#[test]
fn accepts_indexed_output_second_input() {
    let tx = Tx { inputs: two_inputs(), outputs: three_outputs(), index: 1, ..Default::default() };
    spend().tx(tx).accepts();
}

#[test]
fn wrong_key_and_bad_signatures_reject() {
    spend().witness("SIG", "@MSG2").rejects();
    spend().witness("SIG", "@SIG1").rejects(); // sig_all_hash, not the custom digest
    spend().witness("SIG", "@INVALID").rejects();
}

#[test]
fn missing_indexed_output_rejects() {
    // two inputs, index 1, only one output: output_hash(1) is None
    let tx = Tx {
        inputs: two_inputs(),
        outputs: vec![Output { amount: 99_000, ..Default::default() }],
        index: 1,
        ..Default::default()
    };
    // even a signature over the dummy digest cannot satisfy the program
    spend().tx(tx.clone()).rejects();
    spend().witness("SIG", "@INVALID").tx(tx).rejects();
}

#[test]
fn indexed_output_is_committed() {
    let base = Tx { outputs: three_outputs(), ..Default::default() };
    let mut amt = base.clone();
    amt.outputs[0].amount = 39_999;
    spend().signed_tx(base.clone()).tx(amt).rejects();
    let mut scr = base.clone();
    scr.outputs[0].script = vec![0x55];
    spend().signed_tx(base.clone()).tx(scr).rejects();
    let mut ast = base.clone();
    ast.outputs[0].asset = [7; 32];
    spend().signed_tx(base.clone()).tx(ast).rejects();
    // nonce / range-proof-bearing confidential data on indexed output
    let n = Tx { edit: Some(nonce0), ..base.clone() };
    spend().signed_tx(base.clone()).tx(n.clone()).rejects();
    spend().tx(n).accepts();
    let c = Tx { edit: Some(conf_value0), ..base.clone() };
    spend().signed_tx(base.clone()).tx(c.clone()).rejects();
    spend().tx(c).accepts();
}

#[test]
fn indexed_output_selected_by_index() {
    // signed for index 1 of two inputs; executing the same tx at index 0 must reject
    let base = Tx { inputs: two_inputs(), outputs: three_outputs(), index: 1, ..Default::default() };
    let other = Tx { index: 0, ..base.clone() };
    spend().signed_tx(base).tx(other).rejects();
}

#[test]
fn other_outputs_not_committed() {
    let base = Tx { outputs: three_outputs(), ..Default::default() };
    let mut changed = base.clone();
    changed.outputs[1].amount = 1;
    changed.outputs[2].script = vec![0x66];
    changed.outputs.push(Output { amount: 5, script: vec![0x67], ..Default::default() });
    spend().signed_tx(base.clone()).tx(changed).accepts();
    let mut fewer = base.clone();
    fewer.outputs.truncate(1);
    spend().signed_tx(base).tx(fewer).accepts();
}

#[test]
fn surjection_proofs_not_committed() {
    let a = Tx { edit: Some(surj1), ..Default::default() };
    let b = Tx { edit: Some(surj1_other), ..Default::default() };
    spend().signed_tx(a).tx(b).accepts();
    spend().signed_tx(Tx::default()).tx(Tx { edit: Some(surj1), ..Default::default() }).accepts();
}

#[test]
fn inputs_are_committed() {
    let more = Tx { inputs: two_inputs(), ..Default::default() };
    spend().signed_tx(Tx::default()).tx(more.clone()).rejects();
    spend().tx(more).accepts();
    let seq = Tx { inputs: vec![Input { sequence: 5, ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(seq).rejects();
    let amt = Tx { inputs: vec![Input { amount: 100_001, ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(amt).rejects();
    let scr = Tx { inputs: vec![Input { script: vec![0x77], ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(scr).rejects();
}

#[test]
fn version_locktime_genesis_committed() {
    let v = Tx { version: 1, ..Default::default() };
    spend().signed_tx(Tx::default()).tx(v).rejects();
    let l = Tx { locktime: 7, ..Default::default() };
    spend().signed_tx(Tx::default()).tx(l.clone()).rejects();
    spend().tx(l).accepts();
    let g = Tx { genesis: [3; 32], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(g).rejects();
}
