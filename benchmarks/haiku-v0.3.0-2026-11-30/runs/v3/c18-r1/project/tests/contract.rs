mod common;

use common::{Env, Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::elements::{self, RangeProof, SurjectionProof, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");
const X: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const OTHER_KEY: &str = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

/// The digest the contract must check, built from native jets. The raw locktime is passed in
/// because the test knows it; the contract reads it from the transaction.
/// H(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || output_hash(i) || BE32(i))
fn expected(env: &Env, locktime: u32) -> [u8; 32] {
    let index = env.jet("current_index");
    let i = u32::from_be_bytes(index[..4].try_into().unwrap());
    let mut bytes = env.jet("genesis_block_hash");
    bytes.extend(env.jet("genesis_block_hash"));
    bytes.extend(env.jet("version"));
    bytes.extend(locktime.to_be_bytes());
    bytes.extend(env.jet("tap_env_hash"));
    bytes.extend(env.jet("inputs_hash"));
    bytes.extend(env.jet("input_utxos_hash"));
    bytes.extend(env.jet_at("output_hash", i).expect("indexed output missing"));
    bytes.extend(index);
    sha256(&bytes)
}

/// Signed by key A (@MSG1) over the digest of `signed`; `exec` is the transaction that runs.
fn check(signed: Tx, exec: Tx) -> Spend<'static> {
    let locktime = signed.locktime;
    Spend::new(SOURCE)
        .witness("SIG", "@MSG1")
        .signed_tx(signed)
        .tx(exec)
        .message(move |env| expected(env, locktime))
}

/// Signed and executed over the same transaction.
fn same(tx: Tx) -> Spend<'static> {
    check(tx.clone(), tx)
}

/// Confidential indexed output: explicit nonce prefix, range-proof fill and surjection fill.
fn conf_with(tx: &mut elements::Transaction, nonce: &str, range: u8, surj: u8) {
    let point = |prefix: &str| hex::decode(format!("{prefix}{X}")).unwrap();
    let out = &mut tx.output[0];
    out.asset = confidential::Asset::from_commitment(&point("0a")).unwrap();
    out.value = confidential::Value::from_commitment(&point("08")).unwrap();
    out.nonce = confidential::Nonce::from_commitment(&point(nonce)).unwrap();
    out.witness.rangeproof = RangeProof::from_slice(&[range; 675]).unwrap();
    let proof = [vec![1, 0, 1], vec![surj; 64]].concat();
    out.witness.surjection_proof = SurjectionProof::from_slice(&proof).unwrap();
}

fn conf_base(tx: &mut elements::Transaction, _: &mut Vec<ElementsUtxo>) {
    conf_with(tx, "02", 0x11, 0x11);
}
fn conf_nonce(tx: &mut elements::Transaction, _: &mut Vec<ElementsUtxo>) {
    conf_with(tx, "03", 0x11, 0x11);
}
fn conf_range(tx: &mut elements::Transaction, _: &mut Vec<ElementsUtxo>) {
    conf_with(tx, "02", 0x22, 0x11);
}
fn conf_surj(tx: &mut elements::Transaction, _: &mut Vec<ElementsUtxo>) {
    conf_with(tx, "02", 0x11, 0x22);
}

fn confidential(edit: fn(&mut elements::Transaction, &mut Vec<ElementsUtxo>)) -> Tx {
    Tx { edit: Some(edit), ..Default::default() }
}

fn second_input() -> Input {
    Input { txid: [9; 32], ..Default::default() }
}

// ---- acceptance: the requested authorization path ----

#[test]
fn accepts_default_transaction() {
    same(Tx::default()).accepts();
}

#[test]
fn accepts_height_and_time_locktimes() {
    same(Tx::locktime(100)).accepts();
    same(Tx::locktime(600_000_000)).accepts();
}

#[test]
fn accepts_other_versions() {
    for version in [1, 3] {
        same(Tx { version, ..Default::default() }).accepts();
    }
}

#[test]
fn accepts_second_input_at_its_own_index() {
    let tx = Tx { inputs: vec![Input::default(), second_input()], index: 1, ..Default::default() };
    same(tx).accepts();
}

#[test]
fn accepts_when_other_output_changes() {
    let changed = Tx { outputs: vec![Output::default(), Output::fee(2_000)], ..Default::default() };
    check(Tx::default(), changed).accepts();
}

#[test]
fn accepts_when_issuance_changes() {
    // The digest has no issuance commitment.
    let issued = Tx { inputs: vec![Input { issuance: Some(5), ..Default::default() }], ..Default::default() };
    check(Tx::default(), issued).accepts();
}

#[test]
fn accepts_confidential_output_when_signed_as_is() {
    same(confidential(conf_base)).accepts();
}

#[test]
fn accepts_when_surjection_proof_changes() {
    // Output surjection proofs are excluded from output_hash.
    check(confidential(conf_base), confidential(conf_surj)).accepts();
}

// ---- rejection: signatures and digest ----

#[test]
fn rejects_sig_all_hash_signature_instead_of_custom_digest() {
    Spend::new(SOURCE).witness("SIG", "@SIG1").rejects();
}

#[test]
fn rejects_other_key() {
    same(Tx::default()).witness("SIG", "@MSG2").rejects();
}

#[test]
fn rejects_invalid_signature() {
    same(Tx::default()).witness("SIG", "@INVALID").rejects();
}

#[test]
fn rejects_signature_over_other_digest() {
    same(Tx::default()).message(|_| [0u8; 32]).rejects();
}

#[test]
fn rejects_missing_indexed_output() {
    // Two inputs, executing index 1, but only one output.
    let tx = Tx {
        inputs: vec![Input::default(), second_input()],
        outputs: vec![Output::default()],
        index: 1,
        ..Default::default()
    };
    same(tx).message(|_| [0u8; 32]).rejects();
}

// ---- rejection: committed fields ----

#[test]
fn rejects_when_indexed_output_amount_changes() {
    let changed = Tx { outputs: vec![Output { amount: 98_000, ..Default::default() }, Output::fee(2_000)], ..Default::default() };
    check(Tx::default(), changed).rejects();
}

#[test]
fn rejects_when_indexed_output_script_changes() {
    let changed = Tx { outputs: vec![Output { script: vec![0x53], ..Default::default() }, Output::fee(1_000)], ..Default::default() };
    check(Tx::default(), changed).rejects();
}

#[test]
fn rejects_when_indexed_output_asset_changes() {
    let changed = Tx { outputs: vec![Output { asset: [2; 32], ..Default::default() }, Output::fee(1_000)], ..Default::default() };
    check(Tx::default(), changed).rejects();
}

#[test]
fn rejects_when_output_becomes_confidential() {
    check(Tx::default(), confidential(conf_base)).rejects();
}

#[test]
fn rejects_when_output_nonce_changes() {
    check(confidential(conf_base), confidential(conf_nonce)).rejects();
}

#[test]
fn rejects_when_output_range_proof_changes() {
    check(confidential(conf_base), confidential(conf_range)).rejects();
}

#[test]
fn rejects_when_another_input_is_added() {
    let more = Tx { inputs: vec![Input::default(), second_input()], ..Default::default() };
    check(Tx::default(), more).rejects();
}

#[test]
fn rejects_when_executing_input_utxo_amount_changes() {
    let changed = Tx { inputs: vec![Input { amount: 100_001, ..Default::default() }], ..Default::default() };
    check(Tx::default(), changed).rejects();
}

#[test]
fn rejects_when_sequence_changes() {
    check(Tx::sequence(0xffff_fffe), Tx::sequence(0xffff_fffd)).rejects();
}

#[test]
fn rejects_when_annex_is_added() {
    let annexed = Tx { inputs: vec![Input { annex: Some(vec![1]), ..Default::default() }], ..Default::default() };
    check(Tx::default(), annexed).rejects();
}

#[test]
fn rejects_when_locktime_changes() {
    check(Tx::locktime(100), Tx::locktime(101)).rejects();
}

#[test]
fn rejects_when_version_changes() {
    check(Tx::default(), Tx { version: 1, ..Default::default() }).rejects();
}

#[test]
fn rejects_when_genesis_changes() {
    check(Tx::default(), Tx { genesis: [7; 32], ..Default::default() }).rejects();
}

#[test]
fn rejects_when_internal_key_changes() {
    check(Tx::default(), Tx { internal_key: OTHER_KEY, ..Default::default() }).rejects();
}

#[test]
fn rejects_when_executing_index_changes() {
    let moved = Tx { inputs: vec![Input::default(), second_input()], index: 1, ..Default::default() };
    check(Tx::default(), moved).rejects();
}
