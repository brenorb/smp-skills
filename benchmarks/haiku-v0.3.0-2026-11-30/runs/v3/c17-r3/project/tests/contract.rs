mod common;
use common::{Env, Input, Output, Spend, Tx, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Key B's x-only public key, used as an alternate internal key.
const KEY_B: &str = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

/// Independent expected digest: H(G || G || BE32(V) || BE32(L) || E || inputs_hash ||
/// input_utxos_hash || BE32(i)), assembled from native jets in the signed environment.
fn digest(env: &Env) -> [u8; 32] {
    let mut bytes = Vec::new();
    bytes.extend(env.jet("genesis_block_hash"));
    bytes.extend(env.jet("genesis_block_hash"));
    bytes.extend(env.jet("version"));
    bytes.extend(env.jet("lock_time"));
    bytes.extend(env.jet("tap_env_hash"));
    bytes.extend(env.jet("inputs_hash"));
    bytes.extend(env.jet("input_utxos_hash"));
    bytes.extend(env.jet("current_index"));
    sha256(&bytes)
}

/// Spend signed by key A (`@MSG1`) over the digest above.
fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("SIG", "@MSG1").message(digest)
}

/// Two-input transaction; the executing input is `index`.
fn two_inputs(index: usize) -> Tx {
    Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        index,
        ..Default::default()
    }
}

// ---- Acceptance ----

#[test]
fn key_a_signature_over_digest_accepts() {
    spend().accepts();
}

#[test]
fn accepts_at_nonzero_input_index() {
    spend().tx(two_inputs(1)).accepts();
}

#[test]
fn accepts_with_nonfinal_locktime() {
    spend().tx(Tx::locktime(500)).accepts();
}

#[test]
fn accepts_with_height_range_locktime_and_version_one() {
    spend().tx(Tx { version: 1, locktime: 499_999_999, ..Default::default() }).accepts();
}

#[test]
fn accepts_when_outputs_change() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(changed).accepts();
}

#[test]
fn accepts_with_extra_outputs() {
    let more = Tx {
        outputs: vec![Output::default(), Output { script: vec![0x53], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(more).accepts();
}

#[test]
fn accepts_when_issuance_changes() {
    let issued = Tx {
        inputs: vec![Input { issuance: Some(5), ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(issued).accepts();
}

// ---- Rejection: authorization ----

#[test]
fn other_key_b_signature_rejects() {
    spend().witness("SIG", "@MSG2").rejects();
}

#[test]
fn invalid_signature_rejects() {
    spend().witness("SIG", "@INVALID").rejects();
}

#[test]
fn key_a_signature_over_sig_all_hash_rejects() {
    spend().witness("SIG", "@SIG1").rejects();
}

#[test]
fn missing_witness_fails_at_satisfaction() {
    let error = Spend::new(SOURCE).message(digest).run().expect_err("no witness supplied");
    assert_eq!(error.stage, "satisfaction", "unexpected failure: {}", error.message);
}

// ---- Rejection: each committed field ----

#[test]
fn rejects_when_version_changes() {
    spend().signed_tx(Tx::default()).tx(Tx { version: 3, ..Default::default() }).rejects();
}

#[test]
fn rejects_when_locktime_changes() {
    spend().signed_tx(Tx::default()).tx(Tx::locktime(5)).rejects();
}

#[test]
fn rejects_when_genesis_changes() {
    spend().signed_tx(Tx::default()).tx(Tx { genesis: [1; 32], ..Default::default() }).rejects();
}

#[test]
fn rejects_when_internal_key_changes() {
    spend().signed_tx(Tx::default()).tx(Tx { internal_key: KEY_B, ..Default::default() }).rejects();
}

#[test]
fn rejects_when_executing_index_changes() {
    spend().signed_tx(two_inputs(0)).tx(two_inputs(1)).rejects();
}

#[test]
fn rejects_when_input_is_added() {
    spend().signed_tx(Tx::default()).tx(two_inputs(0)).rejects();
}

#[test]
fn rejects_when_outpoint_txid_changes() {
    let moved = Tx { inputs: vec![Input { txid: [7; 32], ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(moved).rejects();
}

#[test]
fn rejects_when_outpoint_vout_changes() {
    let moved = Tx { inputs: vec![Input { vout: 1, ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(moved).rejects();
}

#[test]
fn rejects_when_sequence_changes() {
    let resequenced = Tx {
        inputs: vec![Input { sequence: 0xffff_fffd, ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(resequenced).rejects();
}

#[test]
fn rejects_when_annex_is_added() {
    let annexed = Tx {
        inputs: vec![Input { annex: Some(vec![1, 2, 3]), ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(annexed).rejects();
}

#[test]
fn rejects_when_utxo_amount_changes() {
    let amount = Tx { inputs: vec![Input { amount: 100_001, ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(amount).rejects();
}

#[test]
fn rejects_when_utxo_asset_changes() {
    let asset = Tx { inputs: vec![Input { asset: [2; 32], ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(asset).rejects();
}

#[test]
fn rejects_when_utxo_script_changes() {
    let script = Tx { inputs: vec![Input { script: vec![0x52], ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(script).rejects();
}

#[test]
fn rejects_when_other_input_utxo_changes() {
    let mut signed = two_inputs(0);
    signed.inputs[1].amount = 50_000;
    let mut changed = two_inputs(0);
    changed.inputs[1].amount = 60_000;
    spend().signed_tx(signed).tx(changed).rejects();
}
