mod common;
use common::{pubkey, sha256, Env, Input, Output, Spend, Tx};
use simplex::simplicityhl::elements;

const SOURCE: &str = include_str!("../simf/contract.simf");
const KEY_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";

/// Independent reference digest, assembled from native jets:
/// H(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || output_hash(i) || BE32(i))
fn digest(env: &Env) -> [u8; 32] {
    let i_bytes = env.jet("current_index");
    let i = u32::from_be_bytes(i_bytes.clone().try_into().unwrap());
    let g = env.jet("genesis_block_hash");
    let mut b = vec![];
    b.extend(&g);
    b.extend(&g);
    b.extend(env.jet("version"));
    b.extend(env.jet("lock_time"));
    b.extend(env.jet("tap_env_hash"));
    b.extend(env.jet("inputs_hash"));
    b.extend(env.jet("input_utxos_hash"));
    // Missing output: sign something anyway, the contract must reject.
    b.extend(env.jet_at("output_hash", i).unwrap_or(vec![0; 32]));
    b.extend(i_bytes);
    sha256(&b)
}

fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("SIGNATURE", "@MSG1").message(digest)
}

fn two_inputs(index: usize) -> Tx {
    Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        outputs: vec![
            Output::default(),
            Output { amount: 50_000, script: vec![0x53], ..Default::default() },
            Output::fee(1_000),
        ],
        index,
        ..Default::default()
    }
}

#[test]
fn key_a_is_test_key_1() {
    assert_eq!(pubkey(1), KEY_A);
    assert!(SOURCE.contains(&KEY_A[2..]));
}

#[test]
fn key_a_signature_over_digest_accepts() {
    spend().accepts();
    spend().tx(two_inputs(0)).accepts();
    spend().tx(two_inputs(1)).accepts();
    spend().tx(Tx { locktime: 700_000_000, version: 1, genesis: [5; 32], ..Tx::sequence(0) }).accepts();
    let annexed = Tx { inputs: vec![Input { annex: Some(vec![1, 2, 3]), ..Default::default() }], ..Default::default() };
    spend().tx(annexed).accepts();
}

#[test]
fn wrong_signatures_reject() {
    spend().witness("SIGNATURE", "@MSG2").rejects();
    spend().witness("SIGNATURE", "@INVALID").rejects();
    // A signature over sig_all_hash is not the requested message.
    spend().witness("SIGNATURE", "@SIG1").rejects();
}

#[test]
fn only_key_a_is_accepted() {
    // A different deployment key would accept key 2; the fixed instance does not.
    let other = SOURCE.replace(&KEY_A[2..], &pubkey(2)[2..]);
    Spend::new(&other).witness("SIGNATURE", "@MSG2").message(digest).accepts();
    Spend::new(SOURCE).witness("SIGNATURE", "@MSG2").message(digest).rejects();
}

#[test]
fn missing_output_at_current_index_rejects() {
    // Input index 2 exists, but only outputs 0 and 1.
    let tx = Tx {
        inputs: vec![Input::default(), Input { vout: 1, ..Default::default() }, Input { vout: 2, ..Default::default() }],
        index: 2,
        ..Default::default()
    };
    spend().tx(tx).rejects();
}

fn changed_rejects(signed: Tx, executed: Tx) {
    spend().signed_tx(signed).tx(executed).rejects();
}

fn changed_accepts(signed: Tx, executed: Tx) {
    spend().signed_tx(signed).tx(executed).accepts();
}

#[test]
fn commits_to_genesis_version_locktime_and_tap_env() {
    changed_rejects(Tx::default(), Tx { genesis: [3; 32], ..Default::default() });
    changed_rejects(Tx::default(), Tx { version: 3, ..Default::default() });
    changed_rejects(Tx::default(), Tx::locktime(10));
    // Raw lock time, even when every sequence is final.
    changed_rejects(Tx::sequence(0xffff_ffff), Tx { locktime: 10, ..Tx::sequence(0xffff_ffff) });
    changed_rejects(
        Tx::default(),
        Tx { internal_key: "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798", ..Default::default() },
    );
}

#[test]
fn commits_to_all_inputs() {
    // Outpoint of another input.
    let mut moved = two_inputs(0);
    moved.inputs[1].vout = 7;
    changed_rejects(two_inputs(0), moved);
    // Sequence of another input.
    let mut seq = two_inputs(0);
    seq.inputs[1].sequence = 5;
    changed_rejects(two_inputs(0), seq);
    // Annex of another input.
    let mut annex = two_inputs(0);
    annex.inputs[1].annex = Some(vec![9]);
    changed_rejects(two_inputs(0), annex);
    // Adding an input.
    changed_rejects(Tx::default(), Tx { inputs: two_inputs(0).inputs, ..Default::default() });
}

#[test]
fn commits_to_all_spent_utxos() {
    let mut amount = two_inputs(0);
    amount.inputs[1].amount = 1;
    changed_rejects(two_inputs(0), amount);
    let mut script = two_inputs(0);
    script.inputs[1].script = vec![0x54];
    changed_rejects(two_inputs(0), script);
    let mut asset = two_inputs(0);
    asset.inputs[1].asset = [2; 32];
    changed_rejects(two_inputs(0), asset);
}

#[test]
fn commits_to_output_at_current_index() {
    for index in [0usize, 1] {
        let mut amount = two_inputs(index);
        amount.outputs[index].amount = 1;
        changed_rejects(two_inputs(index), amount);
        let mut script = two_inputs(index);
        script.outputs[index].script = vec![0x55];
        changed_rejects(two_inputs(index), script);
        let mut asset = two_inputs(index);
        asset.outputs[index].asset = [2; 32];
        changed_rejects(two_inputs(index), asset);
    }
    // The output nonce is part of the native output hash.
    let nonce = Tx {
        edit: Some(|tx, _| {
            tx.output[0].nonce = elements::confidential::Nonce::Explicit([3; 32]);
        }),
        ..Default::default()
    };
    changed_rejects(Tx::default(), nonce);
}

#[test]
fn commits_to_current_index() {
    // Same transaction, signed for input 0, executed as input 1.
    changed_rejects(two_inputs(0), two_inputs(1));
}

#[test]
fn other_outputs_are_not_committed() {
    // Output 1 and the fee may change when the current index is 0.
    let mut other = two_inputs(0);
    other.outputs[1].amount = 1;
    other.outputs[1].script = vec![0x56];
    other.outputs[2].amount = 7;
    changed_accepts(two_inputs(0), other);
    // Output 0 may change when the current index is 1.
    let mut first = two_inputs(1);
    first.outputs[0].amount = 2;
    changed_accepts(two_inputs(1), first);
    // Adding or removing outputs other than the indexed one.
    let mut extra = two_inputs(0);
    extra.outputs.push(Output { amount: 3, script: vec![0x57], ..Default::default() });
    changed_accepts(two_inputs(0), extra);
    // Nonce of another output.
    let nonce = Tx {
        edit: Some(|tx, _| {
            tx.output[1].nonce = elements::confidential::Nonce::Explicit([3; 32]);
        }),
        ..Default::default()
    };
    changed_accepts(Tx::default(), nonce);
}

#[test]
fn issuance_is_not_committed() {
    let issuing = Tx { inputs: vec![Input { issuance: Some(5), ..Default::default() }], ..Default::default() };
    changed_accepts(Tx::default(), issuing);
    let mut other = two_inputs(0);
    other.inputs[1].issuance = Some(5);
    changed_accepts(two_inputs(0), other);
}
