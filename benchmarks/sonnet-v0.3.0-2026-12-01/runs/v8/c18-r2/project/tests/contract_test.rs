mod common;
use common::{Env, Input, Output, Spend, Tx, pubkey, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Independent construction of the specified message from native jets.
fn digest(env: &Env) -> [u8; 32] {
    let g = env.jet("genesis_block_hash");
    let i = env.jet("current_index");
    let mut b = vec![];
    b.extend(&g);
    b.extend(&g);
    b.extend(env.jet("version"));
    b.extend(env.jet("lock_time"));
    b.extend(env.jet("tap_env_hash"));
    b.extend(env.jet("inputs_hash"));
    b.extend(env.jet("input_utxos_hash"));
    let idx = u32::from_be_bytes(i.clone().try_into().unwrap());
    b.extend(env.jet_at("output_hash", idx).expect("output exists"));
    b.extend(i);
    sha256(&b)
}

fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("SIGNATURE", "@MSG1").message(digest)
}

fn two_outputs() -> Vec<Output> {
    vec![
        Output::default(),
        Output { amount: 5_000, script: vec![0x53], ..Default::default() },
        Output::fee(1_000),
    ]
}
fn two_inputs() -> Vec<Input> {
    vec![Input::default(), Input { txid: [9; 32], ..Default::default() }]
}

#[test]
fn key_is_a() {
    assert_eq!(pubkey(1), "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
}

#[test]
fn accepts_default_and_indexed() {
    spend().accepts();
    let tx = Tx { inputs: two_inputs(), outputs: two_outputs(), index: 1, ..Default::default() };
    spend().tx(tx).accepts();
}

#[test]
fn wrong_signer_or_invalid_rejects() {
    spend().witness("SIGNATURE", "@MSG2").rejects();
    spend().witness("SIGNATURE", "@INVALID").rejects();
    // plain sig_all_hash signature is not the custom message
    spend().witness("SIGNATURE", "@SIG1").rejects();
}

#[test]
fn missing_output_rejects() {
    // index 1 with a single output
    let tx = Tx { inputs: two_inputs(), outputs: vec![Output::default()], index: 1, ..Default::default() };
    Spend::new(SOURCE).witness("SIGNATURE", "@INVALID").tx(tx).rejects();
}

#[test]
fn signature_covers_indexed_output() {
    let base = Tx { inputs: two_inputs(), outputs: two_outputs(), index: 1, ..Default::default() };
    for changed in [
        Output { amount: 5_001, script: vec![0x53], ..Default::default() },
        Output { script: vec![0x54], amount: 5_000, ..Default::default() },
        Output { asset: [2; 32], amount: 5_000, script: vec![0x53] },
    ] {
        let mut outs = two_outputs();
        outs[1] = changed;
        let tx = Tx { outputs: outs, ..base.clone() };
        spend().signed_tx(base.clone()).tx(tx).rejects();
    }
}

#[test]
fn other_outputs_are_not_committed() {
    let base = Tx { inputs: two_inputs(), outputs: two_outputs(), index: 1, ..Default::default() };
    let mut outs = two_outputs();
    outs[0] = Output { amount: 1, script: vec![0x77], asset: [3; 32] };
    outs[2] = Output::fee(2_000);
    outs.push(Output { amount: 7, ..Default::default() });
    let tx = Tx { outputs: outs, ..base.clone() };
    spend().signed_tx(base.clone()).tx(tx).accepts();
}

#[test]
fn signature_covers_all_inputs_and_utxos() {
    let base = Tx { inputs: two_inputs(), outputs: two_outputs(), ..Default::default() };
    // other input outpoint
    let mut ins = two_inputs();
    ins[1].txid = [8; 32];
    spend().signed_tx(base.clone()).tx(Tx { inputs: ins, ..base.clone() }).rejects();
    // other input sequence
    let mut ins = two_inputs();
    ins[1].sequence = 0xfffffff0;
    spend().signed_tx(base.clone()).tx(Tx { inputs: ins, ..base.clone() }).rejects();
    // extra input
    let mut ins = two_inputs();
    ins.push(Input { txid: [7; 32], ..Default::default() });
    spend().signed_tx(base.clone()).tx(Tx { inputs: ins, ..base.clone() }).rejects();
    // spent utxo amount / script of another input
    let mut ins = two_inputs();
    ins[1].amount = 12_345;
    spend().signed_tx(base.clone()).tx(Tx { inputs: ins, ..base.clone() }).rejects();
    let mut ins = two_inputs();
    ins[1].script = vec![0x55];
    spend().signed_tx(base.clone()).tx(Tx { inputs: ins, ..base.clone() }).rejects();
}

#[test]
fn issuance_is_not_committed() {
    let base = Tx { inputs: two_inputs(), outputs: two_outputs(), ..Default::default() };
    let mut ins = two_inputs();
    ins[1].issuance = Some(10);
    spend().signed_tx(base.clone()).tx(Tx { inputs: ins, ..base.clone() }).accepts();
}

#[test]
fn signature_covers_version_locktime_genesis_index() {
    let base = Tx { inputs: two_inputs(), outputs: two_outputs(), ..Default::default() };
    spend().signed_tx(base.clone()).tx(Tx { version: 1, ..base.clone() }).rejects();
    spend().signed_tx(base.clone()).tx(Tx { locktime: 7, ..base.clone() }).rejects();
    spend().signed_tx(base.clone()).tx(Tx { genesis: [4; 32], ..base.clone() }).rejects();
    spend().signed_tx(base.clone()).tx(Tx { index: 1, ..base.clone() }).rejects();
    spend().signed_tx(base.clone()).tx(Tx { internal_key: "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5", ..base.clone() }).rejects();
}
