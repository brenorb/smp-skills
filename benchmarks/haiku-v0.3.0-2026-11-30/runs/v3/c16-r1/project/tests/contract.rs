mod common;

use common::{Env, Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::elements::{SurjectionProof, Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");
/// Test secret 2 (not key A); a different internal key for the tap environment.
const KEY_B: &str = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

/// Independent model of the commitment, written from the specification with native jets.
///   H(G || G || BE32(version) || BE32(locktime) || E || BE32(seq) || annex || outputs
///     || issuances || surjections)
/// mode 0 = canonical; 1 = annex encoding byte omitted; 2 = outputs/issuances swapped;
/// 3 = current UTXO script hash added (an uncommitted field).
fn digest_variant(env: &Env, version: u32, locktime: u32, mode: u8) -> [u8; 32] {
    let genesis = env.jet("genesis_block_hash");
    let mut bytes = Vec::new();
    bytes.extend(&genesis);
    bytes.extend(&genesis);
    bytes.extend(version.to_be_bytes());
    bytes.extend(locktime.to_be_bytes());
    bytes.extend(env.jet("tap_env_hash"));
    if mode == 3 {
        bytes.extend(env.jet("current_script_hash"));
    }
    bytes.extend(env.jet("current_sequence"));
    if mode != 1 {
        match env.jet_option("current_annex_hash") {
            None => bytes.push(0),
            Some(hash) => {
                bytes.push(1);
                bytes.extend(hash);
            }
        }
    }
    let outputs = env.jet("outputs_hash");
    let issuances = env.jet("issuances_hash");
    if mode == 2 {
        bytes.extend(issuances);
        bytes.extend(outputs);
    } else {
        bytes.extend(outputs);
        bytes.extend(issuances);
    }
    bytes.extend(env.jet("output_surjection_proofs_hash"));
    sha256(&bytes)
}

fn digest_for(version: u32, locktime: u32) -> impl Fn(&Env) -> [u8; 32] {
    move |env: &Env| digest_variant(env, version, locktime, 0)
}

/// Key A (test secret 1) signs `signed`'s commitment; `exec` is what the program runs in.
fn check(signed: Tx, exec: Tx) -> Spend<'static> {
    let digest = digest_for(signed.version, signed.locktime);
    Spend::new(SOURCE).witness("SIG", "@MSG1").message(digest).signed_tx(signed).tx(exec)
}

fn same(tx: Tx) -> Spend<'static> {
    check(tx.clone(), tx)
}

fn annexed(annex: Option<Vec<u8>>) -> Tx {
    let mut tx = Tx::default();
    tx.inputs[0].annex = annex;
    tx
}

fn confidential_with(tx: &mut Transaction, proof_byte: u8) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let point = |prefix: &str| hex::decode(format!("{prefix}{x}")).unwrap();
    tx.output[0].asset = confidential::Asset::from_commitment(&point("0a")).unwrap();
    tx.output[0].value = confidential::Value::from_commitment(&point("08")).unwrap();
    tx.output[0].nonce = confidential::Nonce::from_commitment(&point("02")).unwrap();
    let proof = [vec![1, 0, 1], vec![proof_byte; 64]].concat();
    tx.output[0].witness.surjection_proof = SurjectionProof::from_slice(&proof).unwrap();
}

fn confidential_a(tx: &mut Transaction, _utxos: &mut Vec<ElementsUtxo>) {
    confidential_with(tx, 0x11);
}

fn confidential_b(tx: &mut Transaction, _utxos: &mut Vec<ElementsUtxo>) {
    confidential_with(tx, 0x22);
}

// ---- acceptance ----

#[test]
fn accepts_key_a_signature_over_commitment() {
    same(Tx::default()).accepts();
}

#[test]
fn accepts_nonfinal_locktime_and_other_version() {
    same(Tx::locktime(12_345)).accepts();
    same(Tx { version: 3, ..Tx::default() }).accepts();
}

#[test]
fn accepts_with_annex_present() {
    same(annexed(Some(vec![0xaa, 0xbb]))).accepts();
}

#[test]
fn accepts_when_current_outpoint_changes() {
    let exec = Tx { inputs: vec![Input { txid: [9; 32], vout: 3, ..Input::default() }], ..Tx::default() };
    check(Tx::default(), exec).accepts();
}

#[test]
fn accepts_when_current_asset_value_script_change() {
    let exec = Tx {
        inputs: vec![Input { asset: [2; 32], amount: 5, script: vec![0x53], ..Input::default() }],
        ..Tx::default()
    };
    check(Tx::default(), exec).accepts();
}

#[test]
fn accepts_when_other_input_changes() {
    let signed = Tx { inputs: vec![Input::default(), Input::default()], ..Tx::default() };
    let other = Input {
        txid: [8; 32],
        vout: 1,
        sequence: 7,
        asset: [3; 32],
        amount: 1,
        script: vec![0x54],
        ..Input::default()
    };
    let exec = Tx { inputs: vec![Input::default(), other], ..Tx::default() };
    check(signed, exec).accepts();
}

#[test]
fn accepts_at_other_index_with_same_sequence() {
    // No current-index bytes are committed: the same signed commitment executes at input 1.
    let signed = Tx { inputs: vec![Input::default(), Input::default()], ..Tx::default() };
    let exec = Tx { index: 1, ..signed.clone() };
    check(signed, exec).accepts();
}

#[test]
fn accepts_with_confidential_outputs_as_signed() {
    same(Tx { edit: Some(confidential_a), ..Tx::default() }).accepts();
}

// ---- rejection: signature checks ----

#[test]
fn rejects_signature_from_other_key() {
    check(Tx::default(), Tx::default()).witness("SIG", "@MSG2").rejects();
}

#[test]
fn rejects_invalid_signature() {
    check(Tx::default(), Tx::default()).witness("SIG", "@INVALID").rejects();
}

#[test]
fn rejects_key_a_signature_over_sig_all_hash() {
    // Key A signs the native sig_all_hash, not the commitment defined by this contract.
    check(Tx::default(), Tx::default()).witness("SIG", "@SIG1").rejects();
}

#[test]
fn missing_witness_stops_at_satisfaction() {
    let err = Spend::new(SOURCE).run().expect_err("a missing SIG must not satisfy");
    assert_eq!(err.stage, "satisfaction", "{}", err.message);
}

// ---- rejection: committed fields ----

#[test]
fn rejects_changed_current_sequence() {
    check(Tx::sequence(0xffff_fffe), Tx::sequence(0xffff_fffd)).rejects();
}

#[test]
fn rejects_changed_raw_locktime() {
    check(Tx::locktime(100), Tx::locktime(101)).rejects();
}

#[test]
fn rejects_changed_version() {
    check(Tx::default(), Tx { version: 3, ..Tx::default() }).rejects();
}

#[test]
fn rejects_changed_output_amount() {
    let exec = Tx {
        outputs: vec![Output { amount: 98_000, ..Output::default() }, Output::fee(2_000)],
        ..Tx::default()
    };
    check(Tx::default(), exec).rejects();
}

#[test]
fn rejects_changed_output_script() {
    let exec = Tx {
        outputs: vec![Output { script: vec![0x53], ..Output::default() }, Output::fee(1_000)],
        ..Tx::default()
    };
    check(Tx::default(), exec).rejects();
}

#[test]
fn rejects_annex_added() {
    check(Tx::default(), annexed(Some(vec![1]))).rejects();
}

#[test]
fn rejects_annex_removed() {
    check(annexed(Some(vec![1])), Tx::default()).rejects();
}

#[test]
fn rejects_annex_changed() {
    check(annexed(Some(vec![1])), annexed(Some(vec![2]))).rejects();
}

#[test]
fn rejects_issuance_on_current_input() {
    let exec = Tx { inputs: vec![Input { issuance: Some(5), ..Input::default() }], ..Tx::default() };
    check(Tx::default(), exec).rejects();
}

#[test]
fn rejects_added_input_even_without_issuance() {
    // issuances_hash has an absence marker per input, so adding an input changes it.
    let exec = Tx { inputs: vec![Input::default(), Input::default()], ..Tx::default() };
    check(Tx::default(), exec).rejects();
}

#[test]
fn rejects_changed_internal_key() {
    check(Tx::default(), Tx { internal_key: KEY_B, ..Tx::default() }).rejects();
}

#[test]
fn rejects_changed_genesis_hash() {
    check(Tx::default(), Tx { genesis: [7; 32], ..Tx::default() }).rejects();
}

#[test]
fn rejects_changed_surjection_proof_only() {
    // Same output fields and range proof; only the surjection proof differs.
    let signed = Tx { edit: Some(confidential_a), ..Tx::default() };
    let exec = Tx { edit: Some(confidential_b), ..Tx::default() };
    check(signed, exec).rejects();
}

// ---- rejection: wrong digests signed by key A ----

#[test]
fn rejects_digest_without_annex_encoding() {
    check(Tx::default(), Tx::default())
        .message(|env: &Env| digest_variant(env, 2, 0, 1))
        .rejects();
}

#[test]
fn rejects_digest_with_outputs_and_issuances_swapped() {
    check(Tx::default(), Tx::default())
        .message(|env: &Env| digest_variant(env, 2, 0, 2))
        .rejects();
}

#[test]
fn rejects_digest_with_uncommitted_utxo_script() {
    check(Tx::default(), Tx::default())
        .message(|env: &Env| digest_variant(env, 2, 0, 3))
        .rejects();
}

#[test]
fn rejects_digest_with_wrong_version() {
    // The signature commits to version 3; the program executes version 2.
    check(Tx::default(), Tx::default())
        .message(|env: &Env| digest_variant(env, 3, 0, 0))
        .rejects();
}
