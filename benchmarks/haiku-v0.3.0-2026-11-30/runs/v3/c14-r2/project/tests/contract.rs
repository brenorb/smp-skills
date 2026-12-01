mod common;
use common::{Env, Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::elements::{SurjectionProof, Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Key A is secret 1 (the generator point), so `@MSG1` signs with the contract's key.
fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("SIG", "@MSG1").message(digest)
}

/// Expected message, computed from native jets rather than the contract's code:
/// H(G || G || BE32(V) || BE32(L) || E || input_hash(i) || input_utxo_hash(i)
///   || outputs_hash || issuances_hash || output_surjection_proofs_hash)
fn digest(env: &Env) -> [u8; 32] {
    let index = u32::from_be_bytes(env.jet("current_index").try_into().unwrap());
    let mut bytes = Vec::new();
    bytes.extend(env.jet("genesis_block_hash"));
    bytes.extend(env.jet("genesis_block_hash"));
    bytes.extend(env.jet("version"));
    bytes.extend(env.jet("lock_time"));
    bytes.extend(env.jet("tap_env_hash"));
    bytes.extend(env.jet_at("input_hash", index).unwrap());
    bytes.extend(env.jet_at("input_utxo_hash", index).unwrap());
    bytes.extend(env.jet("outputs_hash"));
    bytes.extend(env.jet("issuances_hash"));
    bytes.extend(env.jet("output_surjection_proofs_hash"));
    sha256(&bytes)
}

fn other_input() -> Input {
    Input { txid: [9; 32], ..Default::default() }
}

fn two_inputs(index: usize) -> Tx {
    Tx { inputs: vec![Input::default(), other_input()], index, ..Default::default() }
}

fn confidential_with_proof(tx: &mut Transaction, fill: u8) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let point = |prefix: &str| hex::decode(format!("{prefix}{x}")).unwrap();
    tx.output[0].asset = confidential::Asset::from_commitment(&point("0a")).unwrap();
    tx.output[0].value = confidential::Value::from_commitment(&point("08")).unwrap();
    tx.output[0].nonce = confidential::Nonce::from_commitment(&point("02")).unwrap();
    let proof = [vec![1, 0, 1], vec![fill; 64]].concat();
    tx.output[0].witness.surjection_proof = SurjectionProof::from_slice(&proof).unwrap();
}

fn confidential_output(tx: &mut Transaction, _utxos: &mut Vec<ElementsUtxo>) {
    confidential_with_proof(tx, 0x11)
}

fn confidential_output_other_proof(tx: &mut Transaction, _utxos: &mut Vec<ElementsUtxo>) {
    confidential_with_proof(tx, 0x22)
}

// ---- Acceptance: valid signature over the committed message ----

#[test]
fn accepts_valid_signature_default_transaction() {
    spend().accepts();
}

#[test]
fn accepts_other_versions_and_locks() {
    // The policy restricts none of these; the message commits to whatever the spend uses.
    spend().tx(Tx { version: 1, ..Default::default() }).accepts();
    spend().tx(Tx { version: 3, ..Default::default() }).accepts();
    spend().tx(Tx { locktime: 500_000, ..Tx::sequence(0xffff_fffe) }).accepts();
    spend().tx(Tx { locktime: 1_700_000_000, ..Tx::sequence(0xffff_fffe) }).accepts();
    spend().tx(Tx::sequence(0xffff_ffff)).accepts();
}

#[test]
fn accepts_extra_outputs_and_amounts() {
    let outputs = vec![
        Output { amount: 40_000, ..Default::default() },
        Output { amount: 59_000, script: vec![0x53], ..Default::default() },
        Output::fee(1_000),
    ];
    spend().tx(Tx { outputs, ..Default::default() }).accepts();
}

#[test]
fn accepts_executing_second_input() {
    spend().tx(two_inputs(1)).accepts();
}

#[test]
fn accepts_confidential_output_when_signed_identically() {
    let conf = Tx { edit: Some(confidential_output), ..Default::default() };
    spend().signed_tx(conf.clone()).tx(conf).accepts();
}

// ---- Rejection: witness and key ----

#[test]
fn rejects_signature_from_other_key() {
    spend().witness("SIG", "@MSG2").rejects();
}

#[test]
fn rejects_invalid_signature() {
    spend().witness("SIG", "@INVALID").rejects();
}

#[test]
fn rejects_signature_over_sig_all_hash_instead_of_message() {
    spend().witness("SIG", "@SIG1").rejects();
}

#[test]
fn rejects_missing_witness() {
    let err = Spend::new(SOURCE).message(digest).run().expect_err("missing witness must fail");
    assert_eq!(err.stage, "satisfaction", "{}", err.message);
}

// ---- Rejection: committed fields change between signing and execution ----

#[test]
fn rejects_changed_version() {
    spend().signed_tx(Tx::default()).tx(Tx { version: 1, ..Default::default() }).rejects();
}

#[test]
fn rejects_changed_lock_time() {
    spend().signed_tx(Tx::locktime(0)).tx(Tx::locktime(5)).rejects();
    spend().signed_tx(Tx::locktime(500_000)).tx(Tx::locktime(500_001)).rejects();
    spend().signed_tx(Tx::locktime(1_700_000_000)).tx(Tx::locktime(1_700_000_001)).rejects();
}

#[test]
fn rejects_changed_genesis_hash() {
    spend().signed_tx(Tx::default()).tx(Tx { genesis: [1; 32], ..Default::default() }).rejects();
}

#[test]
fn rejects_changed_tap_env_internal_key() {
    let other_key = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
    spend().signed_tx(Tx::default()).tx(Tx { internal_key: other_key, ..Default::default() }).rejects();
}

#[test]
fn rejects_changed_executing_input_sequence() {
    spend().signed_tx(Tx::default()).tx(Tx::sequence(0)).rejects();
}

#[test]
fn rejects_changed_executing_input_outpoint() {
    let moved = Tx { inputs: vec![Input { txid: [7; 32], ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(moved).rejects();
}

#[test]
fn rejects_changed_executing_input_utxo() {
    let amount = Tx { inputs: vec![Input { amount: 100_001, ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(amount).rejects();
    let script = Tx { inputs: vec![Input { script: vec![0x52], ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(script).rejects();
}

#[test]
fn rejects_changed_outputs() {
    let amount = Tx {
        outputs: vec![Output { amount: 98_000, ..Default::default() }, Output::fee(2_000)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(amount).rejects();
    let script = Tx {
        outputs: vec![Output { script: vec![0x53], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(script).rejects();
}

#[test]
fn rejects_changed_surjection_proof_of_confidential_output() {
    let signed = Tx { edit: Some(confidential_output), ..Default::default() };
    let changed = Tx { edit: Some(confidential_output_other_proof), ..Default::default() };
    spend().signed_tx(signed.clone()).tx(changed.clone()).rejects();
    spend().signed_tx(signed).tx(changed).rejects();
}

#[test]
fn rejects_changed_executing_index() {
    // Same two inputs, but the program executes the other one: input_hash(i) differs.
    let signed = two_inputs(0);
    spend().signed_tx(signed).tx(two_inputs(1)).rejects();
}

#[test]
fn rejects_issuance_on_executing_input() {
    // issuances_hash covers every input, so an issuance on input 0 changes the message.
    let issued = Tx { inputs: vec![Input { issuance: Some(5), ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(issued).rejects();
}

#[test]
fn rejects_added_input_through_issuances_hash() {
    // Adding an ordinary input changes issuances_hash (absence markers), so the signature fails.
    spend().signed_tx(Tx::default()).tx(two_inputs(0)).rejects();
}

#[test]
fn accepts_other_input_fields_not_committed() {
    // The message has no other-input identity hash and no input_utxos_hash: changing input 1
    // (outpoint and amount) while input 0 and all issuances stay the same is accepted.
    let base = two_inputs(0);
    let changed = Tx {
        inputs: vec![
            Input::default(),
            Input { txid: [8; 32], amount: 250_000, ..Default::default() },
        ],
        ..two_inputs(0)
    };
    spend().signed_tx(base).tx(changed).accepts();
}
