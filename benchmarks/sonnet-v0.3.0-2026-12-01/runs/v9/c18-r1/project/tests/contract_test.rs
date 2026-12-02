mod common;
use common::{Env, Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::elements::{self, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");
const KEY_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";

/// H(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || output_hash(i) || BE32(i)),
/// assembled from native jet values. A missing output gives a dummy digest (the program must reject).
fn digest(env: &Env) -> [u8; 32] {
    let g = env.jet("genesis_block_hash");
    let i = env.jet("current_index");
    assert_eq!(g.len(), 32);
    assert_eq!(i.len(), 4);
    let idx = u32::from_be_bytes(i.clone().try_into().unwrap());
    let Some(out) = env.jet_at("output_hash", idx) else { return [0x55; 32] };
    let mut b = Vec::new();
    b.extend(&g);
    b.extend(&g);
    let v = env.jet("version");
    let l = env.jet("lock_time");
    assert_eq!((v.len(), l.len()), (4, 4));
    b.extend(v);
    b.extend(l);
    b.extend(env.jet("tap_env_hash"));
    b.extend(env.jet("inputs_hash"));
    b.extend(env.jet("input_utxos_hash"));
    b.extend(out);
    b.extend(i);
    assert_eq!(b.len(), 32 * 6 + 4 * 3);
    sha256(&b)
}

fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("SIGNATURE", "@MSG1").message(digest)
}

fn two_in_three_out() -> Tx {
    Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        outputs: vec![
            Output { amount: 50_000, ..Default::default() },
            Output { amount: 149_000, script: vec![0x53], ..Default::default() },
            Output::fee(1_000),
        ],
        ..Default::default()
    }
}

#[test]
fn fixed_key_is_a_and_test_key_one() {
    assert_eq!(common::pubkey(1), KEY_A);
    assert!(SOURCE.contains(&KEY_A[2..]));
}

#[test]
fn key_a_signature_accepts() {
    spend().accepts();
    spend().tx(Tx { version: 1, locktime: 700_000_000, ..Tx::sequence(0xffff_ffff) }).accepts();
    spend().tx(Tx { genesis: [7; 32], ..Tx::locktime(123) }).accepts();
    let mut annexed = two_in_three_out();
    annexed.inputs[0].annex = Some(vec![1, 2, 3]);
    spend().tx(annexed).accepts();
}

#[test]
fn accepts_at_nonzero_index() {
    spend().tx(Tx { index: 1, ..two_in_three_out() }).accepts();
}

#[test]
fn wrong_signatures_reject() {
    spend().witness("SIGNATURE", "@MSG2").rejects();
    spend().witness("SIGNATURE", "@INVALID").rejects();
    // A key A signature over sig_all_hash is not a signature over the custom digest.
    spend().witness("SIGNATURE", "@SIG1").rejects();
    // A key A signature over a near-miss digest (outputs_hash instead of output_hash(i)).
    Spend::new(SOURCE)
        .witness("SIGNATURE", "@MSG1")
        .message(|env: &Env| {
            let mut b = env.jet("genesis_block_hash");
            b.extend(env.jet("genesis_block_hash"));
            b.extend(env.jet("version"));
            b.extend(env.jet("lock_time"));
            b.extend(env.jet("tap_env_hash"));
            b.extend(env.jet("inputs_hash"));
            b.extend(env.jet("input_utxos_hash"));
            b.extend(env.jet("outputs_hash")); // aggregate instead of output_hash(i)
            b.extend(env.jet("current_index"));
            sha256(&b)
        })
        .rejects();
}

#[test]
fn output_at_current_index_must_exist() {
    let tx = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }, Input { txid: [8; 32], ..Default::default() }],
        outputs: vec![Output::default(), Output::fee(1_000)],
        index: 2,
        ..Default::default()
    };
    spend().tx(tx.clone()).rejects();
    // Same inputs with a third output: accepted.
    let mut ok = tx;
    ok.outputs.push(Output { amount: 200_000, ..Default::default() });
    spend().tx(ok).accepts();
}

fn changed(signed: Tx, executed: Tx) -> Spend<'static> {
    spend().signed_tx(signed).tx(executed)
}

#[test]
fn commits_to_indexed_output() {
    let base = Tx { index: 1, ..two_in_three_out() };
    let mut t = base.clone();
    t.outputs[1].amount = 149_001;
    changed(base.clone(), t).rejects();
    let mut t = base.clone();
    t.outputs[1].script = vec![0x54];
    changed(base.clone(), t).rejects();
    let mut t = base.clone();
    t.outputs[1].asset = [2; 32];
    changed(base.clone(), t).rejects();
    // Nonce of the indexed output.
    let nonce: fn(&mut elements::Transaction, &mut Vec<ElementsUtxo>) = |tx, _| {
        tx.output[1].nonce = confidential::Nonce::Explicit([3; 32]);
    };
    changed(base.clone(), Tx { edit: Some(nonce), ..base.clone() }).rejects();
}

#[test]
fn does_not_commit_to_other_outputs() {
    let base = Tx { index: 1, ..two_in_three_out() };
    let mut t = base.clone();
    t.outputs[0].amount = 1;
    t.outputs[0].script = vec![0x6a];
    t.outputs[2].amount = 7;
    changed(base.clone(), t).accepts();
    let mut t = base.clone();
    t.outputs.push(Output { amount: 5, ..Default::default() });
    changed(base.clone(), t).accepts();
    let nonce: fn(&mut elements::Transaction, &mut Vec<ElementsUtxo>) = |tx, _| {
        tx.output[0].nonce = confidential::Nonce::Explicit([3; 32]);
    };
    changed(base.clone(), Tx { edit: Some(nonce), ..base.clone() }).accepts();
}

#[test]
fn does_not_commit_to_issuance() {
    let base = two_in_three_out();
    let mut t = base.clone();
    t.inputs[1].issuance = Some(10);
    changed(base.clone(), t).accepts();
    let mut t = base.clone();
    t.inputs[0].issuance = Some(10);
    changed(base, t).accepts();
}

#[test]
fn commits_to_header_fields() {
    let base = Tx::locktime(100);
    changed(base.clone(), Tx { version: 3, ..base.clone() }).rejects();
    changed(base.clone(), Tx { locktime: 101, ..base.clone() }).rejects();
    // Raw lock time is committed even when every sequence is final.
    let fin = Tx::sequence(0xffff_ffff);
    changed(fin.clone(), Tx { locktime: 5, ..fin }).rejects();
    changed(base.clone(), Tx { genesis: [1; 32], ..base.clone() }).rejects();
}

#[test]
fn commits_to_tap_env() {
    let base = Tx::default();
    let other = Tx { internal_key: "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5", ..Tx::default() };
    changed(base, other).rejects();
}

#[test]
fn commits_to_all_inputs() {
    let base = two_in_three_out();
    let mut t = base.clone();
    t.inputs[1].sequence = 5;
    changed(base.clone(), t).rejects();
    let mut t = base.clone();
    t.inputs[1].vout = 1;
    changed(base.clone(), t).rejects();
    let mut t = base.clone();
    t.inputs[1].annex = Some(vec![9]);
    changed(base.clone(), t).rejects();
    let mut t = base.clone();
    t.inputs.push(Input { txid: [4; 32], ..Default::default() });
    changed(base.clone(), t).rejects();
    // Spent UTXO data of another input.
    let mut t = base.clone();
    t.inputs[1].amount = 100_001;
    changed(base.clone(), t).rejects();
    let mut t = base.clone();
    t.inputs[1].script = vec![0x55];
    changed(base.clone(), t).rejects();
    let mut t = base.clone();
    t.inputs[1].asset = [2; 32];
    changed(base, t).rejects();
}

#[test]
fn commits_to_current_index() {
    // Identical outputs at 0 and 1, so only BE32(i) (and the tap env, unchanged) differ.
    let base = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        outputs: vec![Output::default(), Output::default(), Output::fee(2_000)],
        ..Default::default()
    };
    changed(base.clone(), Tx { index: 1, ..base.clone() }).rejects();
    spend().tx(Tx { index: 1, ..base }).accepts();
}
