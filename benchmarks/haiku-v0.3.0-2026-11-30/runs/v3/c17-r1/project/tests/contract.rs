mod common;
use common::{Env, Input, Output, Spend, Tx, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Internal key B (x-only, valid point). Used as an alternative tap internal key.
const B_KEY: &str = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

/// The preimage H(P || inputs_hash || input_utxos_hash || BE32(i)) with
/// P = G || G || BE32(V) || BE32(L) || E, assembled from native jets only.
fn preimage(env: &Env) -> Vec<u8> {
    let genesis = env.jet("genesis_block_hash");
    let mut bytes = Vec::new();
    bytes.extend(&genesis);
    bytes.extend(&genesis);
    bytes.extend(env.jet("version"));
    bytes.extend(env.jet("lock_time"));
    bytes.extend(env.jet("tap_env_hash"));
    bytes.extend(env.jet("inputs_hash"));
    bytes.extend(env.jet("input_utxos_hash"));
    bytes.extend(env.jet("current_index"));
    bytes
}

fn digest(env: &Env) -> [u8; 32] {
    sha256(&preimage(env))
}

/// Key A (secret 1) signs the custom digest.
fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("SIG", "@MSG1").message(digest)
}

fn two_inputs() -> Vec<Input> {
    vec![Input::default(), Input { txid: [9; 32], vout: 1, ..Default::default() }]
}

// ---- acceptance ----

#[test]
fn key_a_authorizes_default_spend() {
    spend().accepts();
}

#[test]
fn key_a_authorizes_with_locktime_and_nonfinal_sequence() {
    spend().tx(Tx::locktime(500_000)).accepts();
    spend().tx(Tx { locktime: 1_700_000_000, ..Default::default() }).accepts();
}

#[test]
fn key_a_authorizes_second_input_as_executing_index() {
    let base = Tx { inputs: two_inputs(), index: 1, ..Default::default() };
    spend().tx(base).accepts();
}

#[test]
fn outputs_are_not_committed() {
    let base = Tx::default();
    let changed = [
        Tx { outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)], ..Default::default() },
        Tx { outputs: vec![], ..Default::default() },
        Tx {
            outputs: vec![Output { asset: [2; 32], amount: 50_000, script: vec![0x53] }, Output::fee(49_000)],
            ..Default::default()
        },
    ];
    for tx in changed {
        spend().signed_tx(base.clone()).tx(tx).accepts();
    }
}

#[test]
fn issuance_and_script_sig_are_not_committed() {
    let base = Tx::default();
    let issued = Tx { inputs: vec![Input { issuance: Some(5), ..Default::default() }], ..Default::default() };
    spend().signed_tx(base.clone()).tx(issued).accepts();
    let script_sig = Tx {
        inputs: vec![Input { script_sig: vec![0x01, 0x02], ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(base).tx(script_sig).accepts();
}

// ---- rejection: authorization ----

#[test]
fn other_key_rejected() {
    spend().witness("SIG", "@MSG2").rejects();
}

#[test]
fn invalid_signature_rejected() {
    spend().witness("SIG", "@INVALID").rejects();
}

#[test]
fn signature_over_sig_all_hash_rejected() {
    spend().witness("SIG", "@SIG1").rejects();
}

#[test]
fn missing_witness_fails_at_satisfaction() {
    let err = Spend::new(SOURCE).message(digest).run().expect_err("no witness supplied");
    assert_eq!(err.stage, "satisfaction", "{}", err.message);
}

// ---- rejection: committed fields ----

#[test]
fn added_input_rejected() {
    spend().signed_tx(Tx::default()).tx(Tx { inputs: two_inputs(), ..Default::default() }).rejects();
}

#[test]
fn other_input_data_rejected() {
    let base = Tx { inputs: two_inputs(), ..Default::default() };
    let mut seq = two_inputs();
    seq[1].sequence = 0xffff_fffd;
    spend().signed_tx(base.clone()).tx(Tx { inputs: seq, ..base.clone() }).rejects();
    let mut amount = two_inputs();
    amount[1].amount = 100_001;
    spend().signed_tx(base.clone()).tx(Tx { inputs: amount, ..base.clone() }).rejects();
    let mut annex = two_inputs();
    annex[1].annex = Some(vec![0x01]);
    spend().signed_tx(base.clone()).tx(Tx { inputs: annex, ..base.clone() }).rejects();
    let mut outpoint = two_inputs();
    outpoint[1].vout = 2;
    spend().signed_tx(base.clone()).tx(Tx { inputs: outpoint, ..base }).rejects();
}

#[test]
fn outpoint_rejected() {
    let mut txid = Input::default();
    txid.txid = [0x0b; 32];
    spend().signed_tx(Tx::default()).tx(Tx { inputs: vec![txid], ..Default::default() }).rejects();
    let vout = Input { vout: 1, ..Default::default() };
    spend().signed_tx(Tx::default()).tx(Tx { inputs: vec![vout], ..Default::default() }).rejects();
}

#[test]
fn current_sequence_rejected() {
    spend().signed_tx(Tx::default()).tx(Tx::sequence(0xffff_fffd)).rejects();
}

#[test]
fn current_annex_rejected() {
    let annexed = Tx { inputs: vec![Input { annex: Some(vec![0x01]), ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(annexed).rejects();
}

#[test]
fn current_utxo_rejected() {
    let amount = Tx { inputs: vec![Input { amount: 100_001, ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(amount).rejects();
    let asset = Tx { inputs: vec![Input { asset: [2; 32], ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(asset).rejects();
    let script = Tx { inputs: vec![Input { script: vec![0x52], ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(script).rejects();
}

#[test]
fn version_rejected() {
    spend().signed_tx(Tx::default()).tx(Tx { version: 1, ..Default::default() }).rejects();
}

#[test]
fn raw_locktime_rejected() {
    spend().signed_tx(Tx::default()).tx(Tx::locktime(5)).rejects();
}

#[test]
fn genesis_rejected() {
    spend().signed_tx(Tx::default()).tx(Tx { genesis: [1; 32], ..Default::default() }).rejects();
}

#[test]
fn tap_env_rejected() {
    spend().signed_tx(Tx::default()).tx(Tx { internal_key: B_KEY, ..Default::default() }).rejects();
}

#[test]
fn executing_index_rejected() {
    let two = Tx { inputs: two_inputs(), ..Default::default() };
    spend().signed_tx(two.clone()).tx(Tx { index: 1, ..two }).rejects();
}

// ---- rejection: digest layout is exact ----

#[test]
fn extra_output_term_in_digest_rejected() {
    spend()
        .witness("SIG", "@MSG1")
        .message(|env| {
            let mut bytes = preimage(env);
            bytes.extend(env.jet("outputs_hash"));
            sha256(&bytes)
        })
        .rejects();
}

#[test]
fn swapped_input_hashes_rejected() {
    spend()
        .witness("SIG", "@MSG1")
        .message(|env| {
            let mut bytes = Vec::new();
            bytes.extend(env.jet("genesis_block_hash"));
            bytes.extend(env.jet("genesis_block_hash"));
            bytes.extend(env.jet("version"));
            bytes.extend(env.jet("lock_time"));
            bytes.extend(env.jet("tap_env_hash"));
            bytes.extend(env.jet("input_utxos_hash"));
            bytes.extend(env.jet("inputs_hash"));
            bytes.extend(env.jet("current_index"));
            sha256(&bytes)
        })
        .rejects();
}
