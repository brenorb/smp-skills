mod common;
use common::{Env, Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::elements::{SurjectionProof, Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Independent reimplementation of the requested digest, built from native jets:
/// H(G || G || BE32(V) || BE32(L) || E || input_hash(i) || input_utxo_hash(i)
///   || outputs_hash || issuances_hash || output_surjection_proofs_hash)
fn digest(env: &Env) -> [u8; 32] {
    let mut bytes = Vec::new();
    bytes.extend(env.jet("genesis_block_hash"));
    bytes.extend(env.jet("genesis_block_hash"));
    bytes.extend(env.jet("version"));
    bytes.extend(env.jet("lock_time"));
    bytes.extend(env.jet("tap_env_hash"));
    let v = env.jet("current_index");
    let idx = u32::from_be_bytes([v[0], v[1], v[2], v[3]]);
    bytes.extend(env.jet_at("input_hash", idx).unwrap());
    bytes.extend(env.jet_at("input_utxo_hash", idx).unwrap());
    bytes.extend(env.jet("outputs_hash"));
    bytes.extend(env.jet("issuances_hash"));
    bytes.extend(env.jet("output_surjection_proofs_hash"));
    sha256(&bytes)
}

/// Base case: signature by key A (test secret 1) over the digest.
fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("SIG", "@MSG1").message(digest)
}

/// Two inputs; input 1 is a different outpoint (the executing input stays 0).
fn two_inputs() -> Tx {
    Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    }
}

fn conf_proof_a(tx: &mut Transaction, _utxos: &mut Vec<ElementsUtxo>) {
    confidential_output(tx, 0x11);
}

fn conf_proof_b(tx: &mut Transaction, _utxos: &mut Vec<ElementsUtxo>) {
    confidential_output(tx, 0x22);
}

fn confidential_output(tx: &mut Transaction, fill: u8) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let point = |prefix: &str| hex::decode(format!("{prefix}{x}")).unwrap();
    tx.output[0].asset = confidential::Asset::from_commitment(&point("0a")).unwrap();
    tx.output[0].value = confidential::Value::from_commitment(&point("08")).unwrap();
    tx.output[0].nonce = confidential::Nonce::from_commitment(&point("02")).unwrap();
    let proof = [vec![1, 0, 1], vec![fill; 64]].concat();
    tx.output[0].witness.surjection_proof = SurjectionProof::from_slice(&proof).unwrap();
}

// ---------- acceptance ----------

#[test]
fn key_a_signs_digest_accepts_default_tx() {
    spend().accepts();
}

#[test]
fn accepts_with_nonzero_locktime_and_sequence() {
    spend().tx(Tx { locktime: 5, ..Tx::sequence(0) }).accepts();
}

#[test]
fn accepts_two_inputs_when_signed_over_same_tx() {
    spend().tx(two_inputs()).accepts();
}

#[test]
fn other_input_fields_are_not_committed() {
    // Input 1 is not the executing input: its outpoint, sequence and amount are
    // outside input_hash(0) and input_utxo_hash(0), so the signature still holds.
    let base = two_inputs();
    let mut other_outpoint = two_inputs();
    other_outpoint.inputs[1].txid = [7; 32];
    spend().signed_tx(base.clone()).tx(other_outpoint).accepts();

    let mut other_seq = two_inputs();
    other_seq.inputs[1].sequence = 7;
    spend().signed_tx(base.clone()).tx(other_seq).accepts();

    let mut other_amount = two_inputs();
    other_amount.inputs[1].amount = 1;
    spend().signed_tx(base).tx(other_amount).accepts();
}

#[test]
fn confidential_surjection_proof_is_accepted_when_self_signed() {
    let tx = Tx { edit: Some(conf_proof_a), ..Default::default() };
    spend().tx(tx).accepts();
}

// ---------- rejection: wrong key / wrong message ----------

#[test]
fn other_keys_reject() {
    spend().witness("SIG", "@MSG2").rejects();
    spend().witness("SIG", "@MSG3").rejects();
}

#[test]
fn invalid_signature_rejects() {
    spend().witness("SIG", "@INVALID").rejects();
}

#[test]
fn ordinary_sig_all_hash_signature_rejects() {
    // Key A signs sig_all_hash, not the custom digest.
    spend().witness("SIG", "@SIG1").rejects();
}

// ---------- commitment: fields the digest must cover ----------

#[test]
fn version_is_committed() {
    spend().signed_tx(Tx::default()).tx(Tx { version: 3, ..Default::default() }).rejects();
}

#[test]
fn raw_locktime_is_committed() {
    spend().signed_tx(Tx::default()).tx(Tx { locktime: 5, ..Default::default() }).rejects();
}

#[test]
fn genesis_hash_is_committed() {
    spend().signed_tx(Tx::default()).tx(Tx { genesis: [7; 32], ..Default::default() }).rejects();
}

#[test]
fn tap_env_internal_key_is_committed() {
    spend().signed_tx(Tx::default()).tx(Tx { internal_key: "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5", ..Default::default() }).rejects();
}

#[test]
fn executing_input_outpoint_is_committed() {
    let mut changed = Tx::default();
    changed.inputs[0].txid = [9; 32];
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn executing_input_sequence_is_committed() {
    spend().signed_tx(Tx::default()).tx(Tx::sequence(7)).rejects();
}

#[test]
fn executing_input_amount_is_committed() {
    // input_utxo_hash(i) covers the spent value of the executing input.
    let mut changed = Tx::default();
    changed.inputs[0].amount = 99_999;
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn executing_input_script_is_committed() {
    let mut changed = Tx::default();
    changed.inputs[0].script = vec![0x53].into();
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn execution_index_is_committed_via_input_hashes() {
    // Signed as input 0 of a two-input tx; executing as input 1 must fail.
    let mut at_one = two_inputs();
    at_one.index = 1;
    spend().signed_tx(two_inputs()).tx(at_one).rejects();
}

#[test]
fn outputs_are_committed() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn surjection_proof_is_committed() {
    let signed = Tx { edit: Some(conf_proof_a), ..Default::default() };
    let changed = Tx { edit: Some(conf_proof_b), ..Default::default() };
    spend().signed_tx(signed.clone()).tx(changed.clone()).rejects();
    spend().tx(changed).accepts();
    spend().tx(signed).accepts();
}

// ---------- known limitation: all-input issuance hash ----------

#[test]
fn adding_an_ordinary_input_invalidates_signature() {
    // issuances_hash includes absence markers for every input, so the signature
    // over a one-input tx does not verify once an ordinary second input is added.
    spend().signed_tx(Tx::default()).tx(two_inputs()).rejects();
}
