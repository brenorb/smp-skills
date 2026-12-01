mod common;
use common::{Env, Input, Output, Spend, Tx, sha256};
use std::cell::Cell;

const SOURCE: &str = include_str!("../simf/contract.simf");

/// The literal the request fixes. The program as written compares against it.
const LITERAL: &str = "0xae3d019b30529c6044d2b3d7ee2e0ee5db51a7f05ed5db8f089cd5d455f1fc5d";

/// Independent model of H(BE32(V) || BE32(L) || input_script_sigs_hash || BE32(num_inputs)
/// || input_sequences_hash || BE32(num_outputs) || outputs_hash || BE32(i)), assembled from
/// native jets of the transaction environment and the test's own SHA-256.
fn commitment(env: &Env) -> [u8; 32] {
    let mut bytes = Vec::new();
    bytes.extend(env.jet("version"));
    bytes.extend(env.jet("lock_time"));
    bytes.extend(env.jet("input_script_sigs_hash"));
    bytes.extend(env.jet("num_inputs"));
    bytes.extend(env.jet("input_sequences_hash"));
    bytes.extend(env.jet("num_outputs"));
    bytes.extend(env.jet("outputs_hash"));
    bytes.extend(env.jet("current_index"));
    sha256(&bytes)
}

/// The digest the program must compute for `tx`. The fixture computes the custom message
/// before execution, so the run itself is not needed and its outcome is ignored.
fn expected(tx: &Tx) -> [u8; 32] {
    let out = Cell::new(None);
    let _ = Spend::new(SOURCE)
        .tx(tx.clone())
        .message(|env: &Env| {
            let digest = commitment(env);
            out.set(Some(digest));
            digest
        })
        .run();
    out.get().expect("the digest was computed")
}

/// The source with the fixed literal replaced by the commitment of `tx`. Only used to test the
/// accepting path, because no preimage of the fixed literal is known.
fn source_for(tx: &Tx) -> String {
    assert!(SOURCE.contains(LITERAL));
    SOURCE.replace(LITERAL, &format!("0x{}", hex::encode(expected(tx))))
}

/// A transaction that exercises every committed field with non-default values.
fn rich() -> Tx {
    Tx {
        version: 2,
        locktime: 1234,
        inputs: vec![
            Input::default(),
            Input {
                txid: [0x0b; 32],
                vout: 1,
                sequence: 0xffff_fff0,
                script_sig: vec![0xaa, 0xbb],
                amount: 50_000,
                ..Default::default()
            },
        ],
        outputs: vec![
            Output::default(),
            Output { amount: 40_000, script: vec![0x53], ..Default::default() },
            Output::fee(10_000),
        ],
        index: 1,
        ..Default::default()
    }
}

// ---- The literal as written ----

#[test]
fn literal_as_written_rejects_fixture_transactions() {
    // No transaction with these fields is known to hash to the fixed literal, so the program as
    // written must reject the fixture transactions.
    Spend::new(SOURCE).tx(Tx::default()).rejects();
    Spend::new(SOURCE).tx(rich()).rejects();
}

#[test]
fn takes_no_witness() {
    let error = Spend::new(SOURCE).witness("X", "0x00").run().expect_err("no witness exists");
    assert_eq!(error.stage, "witness");
}

// ---- Accepting path, with the literal replaced by the commitment of the tx ----

#[test]
fn accepts_commitment_of_default_transaction() {
    let tx = Tx::default();
    Spend::new(&source_for(&tx)).tx(tx).accepts();
}

#[test]
fn accepts_commitment_of_rich_transaction() {
    let tx = rich();
    Spend::new(&source_for(&tx)).tx(tx).accepts();
}

#[test]
fn accepts_when_only_uncommitted_fields_change() {
    // Input outpoint, UTXO asset/amount/script, issuance, annex, genesis and internal key are not
    // part of the commitment, so the same literal still matches.
    let base = rich();
    let source = source_for(&base);
    let mut variant = base.clone();
    variant.inputs[0].txid = [0x77; 32];
    variant.inputs[0].vout = 9;
    variant.inputs[0].amount = 1;
    variant.inputs[0].script = vec![0x53];
    variant.inputs[0].asset = [0x05; 32];
    variant.inputs[1].issuance = Some(5);
    variant.inputs[1].annex = Some(vec![1, 2, 3]);
    variant.genesis = [0x42; 32];
    variant.internal_key = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
    assert_eq!(expected(&variant), expected(&base));
    Spend::new(&source).tx(variant).accepts();
}

// ---- Rejecting path: each committed field, changed alone, must reject ----

#[test]
fn rejects_each_committed_field_change() {
    let base = rich();
    let source = source_for(&base);
    let mut mutants: Vec<(&str, Tx)> = Vec::new();

    let mut t = base.clone();
    t.version = 1;
    mutants.push(("version", t));

    let mut t = base.clone();
    t.locktime = 1235;
    mutants.push(("lock_time", t));

    let mut t = base.clone();
    t.inputs[1].sequence = 0xffff_fffd;
    mutants.push(("input sequence", t));

    let mut t = base.clone();
    t.inputs[0].script_sig = vec![0x01];
    mutants.push(("input script_sig", t));

    let mut t = base.clone();
    t.inputs.push(Input { txid: [0x0c; 32], ..Default::default() });
    mutants.push(("added input", t));

    let mut t = base.clone();
    t.outputs.pop();
    mutants.push(("removed output", t));

    let mut t = base.clone();
    t.outputs.push(Output { amount: 1, script: vec![0x54], ..Default::default() });
    mutants.push(("added output", t));

    let mut t = base.clone();
    t.outputs[1].amount = 40_001;
    mutants.push(("output amount", t));

    let mut t = base.clone();
    t.outputs[1].script = vec![0x55];
    mutants.push(("output script", t));

    let mut t = base.clone();
    t.outputs[1].asset = [0x09; 32];
    mutants.push(("output asset", t));

    let mut t = base.clone();
    t.index = 0;
    mutants.push(("current_index", t));

    for (name, tx) in mutants {
        let outcome = Spend::new(&source).tx(tx).run();
        let error = outcome.expect_err(name);
        assert_eq!(error.stage, "execution", "{name}: {}", error.message);
    }
}

#[test]
fn rejects_default_transaction_when_fields_change() {
    let base = Tx::default();
    let source = source_for(&base);
    let mut t = base.clone();
    t.version = 3;
    Spend::new(&source).tx(t).rejects();
    Spend::new(&source).tx(Tx::locktime(7)).rejects();
    Spend::new(&source).tx(Tx::sequence(0xffff_fffd)).rejects();
}
