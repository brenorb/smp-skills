mod common;
use common::{Env, Input, Output, Spend, Tx, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Key A is secret 1 of the test keys; `@MSG1` signs the digest below.
const KEY_B_INTERNAL: &str = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

/// Independent reconstruction of H(G || G || BE32(V) || BE32(L) || E || inputs_hash ||
/// input_utxos_hash || BE32(i)) from native jets of the signed transaction.
fn digest(env: &Env) -> [u8; 32] {
    let lock = env.jet("lock_time");
    assert_eq!(lock.len(), 4, "lock_time must be 32-bit");
    let index = env.jet("current_index");
    assert_eq!(index.len(), 4);
    let version = env.jet("version");
    assert_eq!(version.len(), 4);
    let mut bytes = Vec::new();
    bytes.extend(env.jet("genesis_block_hash"));
    bytes.extend(env.jet("genesis_block_hash"));
    bytes.extend(version);
    bytes.extend(lock);
    bytes.extend(env.jet("tap_env_hash"));
    bytes.extend(env.jet("inputs_hash"));
    bytes.extend(env.jet("input_utxos_hash"));
    bytes.extend(index);
    assert_eq!(bytes.len(), 172);
    sha256(&bytes)
}

/// Spend signed by key A over the commitment digest.
fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("SIG", "@MSG1").message(digest)
}

fn two_inputs() -> Vec<Input> {
    vec![Input::default(), Input { txid: [9; 32], amount: 50_000, ..Default::default() }]
}

// ---------- Acceptance ----------

#[test]
fn key_a_accepts_commitment_signature() {
    spend().accepts();
}

#[test]
fn accepts_when_outputs_change() {
    // Outputs are not committed: signed for the default outputs, executed with others.
    let changed = Tx {
        outputs: vec![Output { amount: 1, script: vec![0x53], ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(changed).accepts();
}

#[test]
fn accepts_when_outputs_are_added_or_removed() {
    let more = Tx {
        outputs: vec![Output::default(), Output::default(), Output::fee(1_000)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(more).accepts();
    let none = Tx { outputs: vec![], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(none).accepts();
}

#[test]
fn accepts_when_script_sig_changes() {
    // scriptSig is not part of inputs_hash or input_utxos_hash.
    let changed = Tx {
        inputs: vec![Input { script_sig: vec![0xde, 0xad], ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(changed).accepts();
}

#[test]
fn accepts_executing_second_input_with_matching_signature() {
    let tx = Tx { inputs: two_inputs(), index: 1, ..Default::default() };
    spend().tx(tx).accepts();
}

// ---------- Rejection: signature material ----------

#[test]
fn rejects_standard_sig_all_hash_signature() {
    // Key A over sig_all_hash is a different message than the commitment.
    spend().witness("SIG", "@SIG1").rejects();
}

#[test]
fn rejects_other_key_signature() {
    spend().witness("SIG", "@MSG2").rejects();
}

#[test]
fn rejects_invalid_signature() {
    spend().witness("SIG", "@INVALID").rejects();
}

// ---------- Rejection: committed fields ----------

#[test]
fn rejects_changed_version() {
    let tx = Tx { version: 1, ..Default::default() };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_changed_raw_locktime() {
    let tx = Tx::locktime(5);
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_changed_sequence_of_current_input() {
    let tx = Tx::sequence(0);
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_changed_annex_of_current_input() {
    let tx = Tx {
        inputs: vec![Input { annex: Some(vec![1, 2, 3]), ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_changed_genesis_hash() {
    let tx = Tx { genesis: [1; 32], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_changed_internal_key() {
    // E (tap_env_hash) commits to the internal key.
    let tx = Tx { internal_key: KEY_B_INTERNAL, ..Default::default() };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_changed_current_utxo_script_or_asset() {
    let script = Tx { inputs: vec![Input { script: vec![0x52], ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(script).rejects();
    let asset = Tx { inputs: vec![Input { asset: [2; 32], ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(asset).rejects();
}

#[test]
fn rejects_changed_current_utxo_amount() {
    let tx = Tx { inputs: vec![Input { amount: 100_001, ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_changed_other_input_sequence() {
    let base = Tx { inputs: two_inputs(), index: 0, ..Default::default() };
    let mut other = two_inputs();
    other[1].sequence = 0;
    let tx = Tx { inputs: other, index: 0, ..Default::default() };
    spend().signed_tx(base).tx(tx).rejects();
}

#[test]
fn rejects_changed_other_input_utxo() {
    let base = Tx { inputs: two_inputs(), index: 0, ..Default::default() };
    let mut other = two_inputs();
    other[1].amount = 50_001;
    let tx = Tx { inputs: other, index: 0, ..Default::default() };
    spend().signed_tx(base).tx(tx).rejects();
}

#[test]
fn rejects_changed_other_input_annex() {
    let base = Tx { inputs: two_inputs(), index: 0, ..Default::default() };
    let mut other = two_inputs();
    other[1].annex = Some(vec![7]);
    let tx = Tx { inputs: other, index: 0, ..Default::default() };
    spend().signed_tx(base).tx(tx).rejects();
}

#[test]
fn rejects_added_input() {
    let tx = Tx { inputs: two_inputs(), index: 0, ..Default::default() };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_different_executing_index() {
    // Signed as input 0 of a two-input transaction, executed as input 1.
    let base = Tx { inputs: two_inputs(), index: 0, ..Default::default() };
    let tx = Tx { inputs: two_inputs(), index: 1, ..Default::default() };
    spend().signed_tx(base).tx(tx).rejects();
}
