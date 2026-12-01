mod common;
use common::{Env, Input, Output, Spend, Tx, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");
/// Key B (secret 2): a valid key, but not the fixed key A that the contract verifies.
const KEY_B: &str = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

/// Independent recomputation of the specified digest, from native jets of the signed environment.
/// The raw lock time and the executing index come from the signed transaction (test inputs).
fn digest(locktime: u32, index: usize) -> impl Fn(&Env) -> [u8; 32] {
    move |env: &Env| {
        let mut bytes = Vec::new();
        bytes.extend(env.jet("genesis_block_hash"));
        bytes.extend(env.jet("genesis_block_hash"));
        bytes.extend(env.jet("version"));
        bytes.extend(locktime.to_be_bytes());
        bytes.extend(env.jet("tap_env_hash"));
        bytes.extend(env.jet("current_sequence"));
        match env.jet_option("current_annex_hash") {
            None => bytes.push(0),
            Some(hash) => {
                bytes.push(1);
                bytes.extend(hash);
            }
        }
        bytes.extend(env.jet_at("input_utxo_hash", index as u32).unwrap());
        bytes.extend(env.jet("outputs_hash"));
        bytes.extend(env.jet("issuances_hash"));
        bytes.extend(env.jet("output_surjection_proofs_hash"));
        sha256(&bytes)
    }
}

/// Spend whose signature (@MSG1 = key A over the specified digest) commits to `signed`.
/// Callers chain `.tx(...)` for the executed transaction, or `.witness(...)` to change the signature.
fn authorized(signed: &Tx) -> Spend<'static> {
    Spend::new(SOURCE)
        .witness("SIG", "@MSG1")
        .message(digest(signed.locktime, signed.index))
        .signed_tx(signed.clone())
}

fn two_inputs() -> Tx {
    Tx {
        inputs: vec![Input::default(), Input { txid: [7; 32], ..Default::default() }],
        ..Default::default()
    }
}

// ---- acceptance: the signed fields and the fixed key authorize the spend ----

#[test]
fn accepts_default_transaction() {
    let t = Tx::default();
    authorized(&t).tx(t).accepts();
}

#[test]
fn accepts_with_version_and_locktime() {
    let t = Tx { version: 1, locktime: 1_700_000_000, ..Default::default() };
    authorized(&t).tx(t).accepts();
}

#[test]
fn accepts_with_current_annex() {
    let t = Tx { inputs: vec![Input { annex: Some(vec![0xaa, 0xbb]), ..Default::default() }], ..Default::default() };
    authorized(&t).tx(t).accepts();
}

#[test]
fn accepts_when_current_outpoint_changes() {
    let signed = Tx::default();
    let mut exec = signed.clone();
    exec.inputs[0].txid = [9; 32];
    exec.inputs[0].vout = 2;
    authorized(&signed).tx(exec).accepts();
}

#[test]
fn accepts_when_other_input_outpoint_sequence_and_annex_change() {
    let signed = two_inputs();
    let mut exec = signed.clone();
    exec.inputs[1].txid = [8; 32];
    exec.inputs[1].vout = 5;
    exec.inputs[1].sequence = 0;
    exec.inputs[1].annex = Some(vec![1]);
    authorized(&signed).tx(exec).accepts();
}

#[test]
fn accepts_when_executing_index_changes_between_identical_utxos() {
    // Both inputs spend the same asset, amount and script, so input_utxo_hash(0) == input_utxo_hash(1).
    let signed = Tx {
        inputs: vec![Input::default(), Input { txid: [7; 32], ..Default::default() }],
        index: 0,
        ..Default::default()
    };
    let exec = Tx { index: 1, ..signed.clone() };
    authorized(&signed).tx(exec).accepts();
}

// ---- rejection: each committed field, changed alone, invalidates the signature ----

#[test]
fn rejects_when_current_amount_changes() {
    let signed = Tx::default();
    let mut exec = signed.clone();
    exec.inputs[0].amount = 100_001;
    authorized(&signed).tx(exec).rejects();
}

#[test]
fn rejects_when_current_script_changes() {
    let signed = Tx::default();
    let mut exec = signed.clone();
    exec.inputs[0].script = vec![0x52];
    authorized(&signed).tx(exec).rejects();
}

#[test]
fn rejects_when_current_asset_changes() {
    let signed = Tx::default();
    let mut exec = signed.clone();
    exec.inputs[0].asset = [2; 32];
    authorized(&signed).tx(exec).rejects();
}

#[test]
fn rejects_when_current_sequence_changes() {
    let signed = Tx::default();
    let mut exec = signed.clone();
    exec.inputs[0].sequence = 0xffff_fffd;
    authorized(&signed).tx(exec).rejects();
}

#[test]
fn rejects_when_output_amount_changes() {
    let signed = Tx::default();
    let mut exec = signed.clone();
    exec.outputs[0].amount = 98_000;
    authorized(&signed).tx(exec).rejects();
}

#[test]
fn rejects_when_output_script_changes() {
    let signed = Tx::default();
    let mut exec = signed.clone();
    exec.outputs[0].script = vec![0x53];
    authorized(&signed).tx(exec).rejects();
}

#[test]
fn rejects_when_output_added() {
    let signed = Tx::default();
    let mut exec = signed.clone();
    exec.outputs.push(Output::fee(1));
    authorized(&signed).tx(exec).rejects();
}

#[test]
fn rejects_when_locktime_changes() {
    let signed = Tx::default();
    let exec = Tx { locktime: 1, ..signed.clone() };
    authorized(&signed).tx(exec).rejects();
}

#[test]
fn rejects_when_version_changes() {
    let signed = Tx::default();
    let exec = Tx { version: 1, ..signed.clone() };
    authorized(&signed).tx(exec).rejects();
}

#[test]
fn rejects_when_genesis_changes() {
    let signed = Tx::default();
    let exec = Tx { genesis: [1; 32], ..signed.clone() };
    authorized(&signed).tx(exec).rejects();
}

#[test]
fn rejects_when_internal_key_changes() {
    let signed = Tx::default();
    let exec = Tx { internal_key: KEY_B, ..signed.clone() };
    authorized(&signed).tx(exec).rejects();
}

#[test]
fn rejects_when_annex_added() {
    let signed = Tx::default();
    let mut exec = signed.clone();
    exec.inputs[0].annex = Some(vec![1]);
    authorized(&signed).tx(exec).rejects();
}

#[test]
fn rejects_when_annex_removed() {
    let signed = Tx { inputs: vec![Input { annex: Some(vec![1]), ..Default::default() }], ..Default::default() };
    let exec = Tx::default();
    authorized(&signed).tx(exec).rejects();
}

#[test]
fn rejects_when_current_issuance_added() {
    let signed = Tx::default();
    let mut exec = signed.clone();
    exec.inputs[0].issuance = Some(5);
    authorized(&signed).tx(exec).rejects();
}

#[test]
fn rejects_when_other_input_issuance_added() {
    let signed = two_inputs();
    let mut exec = signed.clone();
    exec.inputs[1].issuance = Some(5);
    authorized(&signed).tx(exec).rejects();
}

#[test]
fn rejects_when_other_input_removed() {
    let signed = two_inputs();
    let exec = Tx::default();
    authorized(&signed).tx(exec).rejects();
}

// ---- rejection: the signature itself must be the fixed key's signature over the digest ----

#[test]
fn rejects_signature_from_other_key() {
    let t = Tx::default();
    authorized(&t).tx(t.clone()).accepts();
    authorized(&t).witness("SIG", "@MSG2").tx(t).rejects();
}

#[test]
fn rejects_invalid_signature() {
    let t = Tx::default();
    authorized(&t).witness("SIG", "@INVALID").tx(t).rejects();
}

#[test]
fn rejects_key_a_signature_over_sig_all_hash() {
    let t = Tx::default();
    authorized(&t).witness("SIG", "@SIG1").tx(t).rejects();
}
