mod common;
use common::{Env, Input, Output, Spend, Tx, pubkey, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");
const KEY_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";

/// Independent expected digest, assembled from native environment jets:
/// H(G || G || BE32(V) || BE32(L) || E || BE32(seq) || annex_enc || outputs_hash
///    || issuances_hash || output_surjection_proofs_hash)
fn digest(env: &Env) -> [u8; 32] {
    let mut bytes = env.jet("genesis_block_hash");
    bytes.extend(env.jet("genesis_block_hash"));
    bytes.extend(env.jet("version"));
    bytes.extend(env.jet("lock_time"));
    bytes.extend(env.jet("tap_env_hash"));
    bytes.extend(env.jet("current_sequence"));
    match env.jet_option("current_annex_hash") {
        None => bytes.push(0),
        Some(hash) => {
            bytes.push(1);
            bytes.extend(hash);
        }
    }
    bytes.extend(env.jet("outputs_hash"));
    bytes.extend(env.jet("issuances_hash"));
    bytes.extend(env.jet("output_surjection_proofs_hash"));
    sha256(&bytes)
}

/// Spend signed by key A over the commitment digest, witness SIG.
fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("SIG", "@MSG1").message(digest)
}

fn two_inputs() -> Vec<Input> {
    vec![
        Input::default(),
        Input { txid: [0x0b; 32], vout: 1, sequence: 0xffff_fffd, ..Default::default() },
    ]
}

// ---- Literals and structure -------------------------------------------------

#[test]
fn key_a_literal_is_test_key_one() {
    assert_eq!(pubkey(1), KEY_A);
}

#[test]
fn missing_witness_stops_at_satisfaction() {
    let err = Spend::new(SOURCE).run().expect_err("no witness must fail");
    assert_eq!(err.stage, "satisfaction", "{}", err.message);
}

// ---- Acceptance -------------------------------------------------------------

#[test]
fn accepts_key_a_signature_over_commitment() {
    spend().accepts();
}

#[test]
fn accepts_with_annex_present() {
    let tx = Tx { inputs: vec![Input { annex: Some(vec![1, 2, 3]), ..Default::default() }], ..Default::default() };
    spend().tx(tx).accepts();
}

#[test]
fn accepts_other_version_and_locktime_when_signed() {
    let tx = Tx { version: 1, locktime: 500, ..Default::default() };
    spend().tx(tx).accepts();
}

#[test]
fn accepts_when_current_outpoint_changes() {
    let tx = Tx { inputs: vec![Input { txid: [9; 32], vout: 3, ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(tx).accepts();
}

#[test]
fn accepts_when_current_utxo_asset_amount_script_change() {
    let tx = Tx {
        inputs: vec![Input { asset: [2; 32], amount: 5, script: vec![0x53], ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(tx).accepts();
}

#[test]
fn accepts_when_other_input_outpoint_sequence_and_utxo_change() {
    let signed = Tx { inputs: two_inputs(), ..Default::default() };
    let mut inputs = two_inputs();
    inputs[1] = Input { txid: [7; 32], vout: 9, sequence: 0, asset: [3; 32], amount: 1, script: vec![0x54], ..Default::default() };
    let tx = Tx { inputs, ..Default::default() };
    spend().signed_tx(signed).tx(tx).accepts();
}

// ---- Rejection: signature validity -------------------------------------------

#[test]
fn rejects_standard_sighash_signature() {
    spend().witness("SIG", "@SIG1").rejects();
}

#[test]
fn rejects_signature_by_other_key() {
    spend().witness("SIG", "@MSG2").rejects();
}

#[test]
fn rejects_invalid_signature() {
    spend().witness("SIG", "@INVALID").rejects();
}

#[test]
fn rejects_signature_over_other_transaction() {
    let other = Tx { version: 1, ..Default::default() };
    spend().signed_tx(other).tx(Tx::default()).rejects();
}

// ---- Rejection: each committed field ------------------------------------------

#[test]
fn rejects_changed_version() {
    spend().signed_tx(Tx::default()).tx(Tx { version: 1, ..Default::default() }).rejects();
}

#[test]
fn rejects_changed_locktime() {
    spend().signed_tx(Tx::default()).tx(Tx { locktime: 5, ..Default::default() }).rejects();
}

#[test]
fn rejects_changed_current_sequence() {
    spend().signed_tx(Tx::default()).tx(Tx::sequence(0)).rejects();
}

#[test]
fn rejects_changed_outputs() {
    let tx = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_added_annex() {
    let tx = Tx { inputs: vec![Input { annex: Some(vec![1]), ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_changed_annex() {
    let with = |a: u8| Tx { inputs: vec![Input { annex: Some(vec![a]), ..Default::default() }], ..Default::default() };
    spend().signed_tx(with(1)).tx(with(2)).rejects();
}

#[test]
fn rejects_added_input_through_issuances_hash() {
    let signed = Tx::default();
    let tx = Tx { inputs: two_inputs(), ..Default::default() };
    spend().signed_tx(signed).tx(tx).rejects();
}

#[test]
fn rejects_other_input_issuance_change() {
    let signed = Tx { inputs: two_inputs(), ..Default::default() };
    let mut inputs = two_inputs();
    inputs[1].issuance = Some(5);
    let tx = Tx { inputs, ..Default::default() };
    spend().signed_tx(signed).tx(tx).rejects();
}

