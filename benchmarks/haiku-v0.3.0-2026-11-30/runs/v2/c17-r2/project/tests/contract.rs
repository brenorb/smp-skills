mod common;
use common::{Env, Input, Output, Spend, Tx, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Key B, a second fixed key used for the internal-key test.
const KEY_B_HEX: &str = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

/// Digest the program must verify, computed independently from native environment jets:
/// H(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || BE32(i)).
/// V and L come from the signed transaction, which the test knows directly.
fn auth_digest(signed: &Tx) -> impl Fn(&Env) -> [u8; 32] + use<> {
    let version = signed.version.to_be_bytes();
    let locktime = signed.locktime.to_be_bytes();
    move |env: &Env| {
        let mut bytes = Vec::new();
        bytes.extend(env.jet("genesis_block_hash"));
        bytes.extend(env.jet("genesis_block_hash"));
        bytes.extend(version);
        bytes.extend(locktime);
        bytes.extend(env.jet("tap_env_hash"));
        bytes.extend(env.jet("inputs_hash"));
        bytes.extend(env.jet("input_utxos_hash"));
        bytes.extend(env.jet("current_index"));
        sha256(&bytes)
    }
}

/// A spend whose witness is a signature by key A (`@MSG1`) over the digest of `signed`.
/// The executed transaction is set separately with `.tx(...)`.
fn committed(signed: Tx) -> Spend<'static> {
    let digest = auth_digest(&signed);
    Spend::new(SOURCE).witness("SIG", "@MSG1").signed_tx(signed).message(digest)
}

/// Two inputs; the second has a different outpoint and its own UTXO.
fn two_inputs(index: usize) -> Tx {
    Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], amount: 50_000, ..Default::default() }],
        index,
        ..Default::default()
    }
}

// ---------- acceptance ----------

#[test]
fn key_a_accepts_default_transaction() {
    let tx = Tx::default();
    committed(tx.clone()).tx(tx).accepts();
}

#[test]
fn accepts_nonfinal_locktime_height() {
    let tx = Tx::locktime(500_000);
    committed(tx.clone()).tx(tx).accepts();
}

#[test]
fn accepts_nonfinal_locktime_time() {
    let tx = Tx::locktime(600_000_000);
    committed(tx.clone()).tx(tx).accepts();
}

#[test]
fn accepts_final_sequence() {
    let tx = Tx::sequence(0xffff_ffff);
    committed(tx.clone()).tx(tx).accepts();
}

#[test]
fn accepts_version_one() {
    let tx = Tx { version: 1, ..Default::default() };
    committed(tx.clone()).tx(tx).accepts();
}

#[test]
fn accepts_when_outputs_change_after_signing() {
    // Outputs are not committed: the executed transaction may pay anywhere.
    let signed = Tx::default();
    let changed = Tx {
        outputs: vec![Output { amount: 1, script: vec![0x53], ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    committed(signed).tx(changed).accepts();
}

#[test]
fn accepts_when_output_count_changes_after_signing() {
    let signed = Tx::default();
    let changed = Tx { outputs: vec![Output::fee(100_000)], ..Default::default() };
    committed(signed).tx(changed).accepts();
}

#[test]
fn accepts_when_executing_input_issuance_changes() {
    // The request commits no issuance data, so a new issuance on the executing input is allowed.
    let signed = Tx::default();
    let changed = Tx { inputs: vec![Input { issuance: Some(5), ..Default::default() }], ..Default::default() };
    committed(signed).tx(changed).accepts();
}

#[test]
fn accepts_second_input_at_index_one() {
    let tx = two_inputs(1);
    committed(tx.clone()).tx(tx).accepts();
}

#[test]
fn accepts_first_input_with_other_input_present() {
    let tx = two_inputs(0);
    committed(tx.clone()).tx(tx).accepts();
}

// ---------- rejection: signature and key ----------

#[test]
fn rejects_sig_all_hash_signature() {
    // @SIG1 signs the native sig_all_hash, not the required message.
    let tx = Tx::default();
    committed(tx.clone()).tx(tx).witness("SIG", "@SIG1").rejects();
}

#[test]
fn rejects_signature_from_other_key() {
    let tx = Tx::default();
    committed(tx.clone()).tx(tx).witness("SIG", "@MSG2").rejects();
}

#[test]
fn rejects_invalid_signature() {
    let tx = Tx::default();
    committed(tx.clone()).tx(tx).witness("SIG", "@INVALID").rejects();
}

// ---------- rejection: each committed field ----------

#[test]
fn rejects_version_change() {
    let signed = Tx::default();
    let executed = Tx { version: 1, ..Default::default() };
    committed(signed).tx(executed).rejects();
}

#[test]
fn rejects_raw_locktime_change() {
    let signed = Tx::locktime(0);
    let executed = Tx::locktime(500);
    committed(signed).tx(executed).rejects();
}

#[test]
fn rejects_raw_locktime_change_with_final_sequence() {
    // Raw lock_time is committed even when every sequence is final.
    let signed = Tx::sequence(0xffff_ffff);
    let executed = Tx { locktime: 500, ..Tx::sequence(0xffff_ffff) };
    committed(signed).tx(executed).rejects();
}

#[test]
fn rejects_genesis_change() {
    let signed = Tx::default();
    let executed = Tx { genesis: [1; 32], ..Default::default() };
    committed(signed).tx(executed).rejects();
}

#[test]
fn rejects_internal_key_change() {
    // The internal key is part of tap_env_hash (E).
    let signed = Tx::default();
    let executed = Tx { internal_key: KEY_B_HEX, ..Default::default() };
    committed(signed).tx(executed).rejects();
}

#[test]
fn rejects_executing_input_sequence_change() {
    let signed = Tx::sequence(0xffff_fffe);
    let executed = Tx::sequence(0xffff_fffd);
    committed(signed).tx(executed).rejects();
}

#[test]
fn rejects_executing_input_outpoint_change() {
    let signed = Tx::default();
    let executed = Tx { inputs: vec![Input { vout: 1, ..Default::default() }], ..Default::default() };
    committed(signed).tx(executed).rejects();
}

#[test]
fn rejects_executing_input_annex_added() {
    let signed = Tx::default();
    let executed = Tx {
        inputs: vec![Input { annex: Some(vec![1, 2, 3]), ..Default::default() }],
        ..Default::default()
    };
    committed(signed).tx(executed).rejects();
}

#[test]
fn rejects_executing_input_utxo_amount_change() {
    let signed = Tx::default();
    let executed = Tx { inputs: vec![Input { amount: 99_999, ..Default::default() }], ..Default::default() };
    committed(signed).tx(executed).rejects();
}

#[test]
fn rejects_executing_input_utxo_script_change() {
    let signed = Tx::default();
    let executed = Tx { inputs: vec![Input { script: vec![0x52], ..Default::default() }], ..Default::default() };
    committed(signed).tx(executed).rejects();
}

#[test]
fn rejects_other_input_utxo_amount_change() {
    // input_utxos_hash covers every spent output, not only the executing input.
    let signed = two_inputs(0);
    let mut executed = two_inputs(0);
    executed.inputs[1].amount = 50_001;
    committed(signed).tx(executed).rejects();
}

#[test]
fn rejects_other_input_sequence_change() {
    // inputs_hash covers every input's sequence.
    let signed = two_inputs(0);
    let mut executed = two_inputs(0);
    executed.inputs[1].sequence = 0xffff_fffd;
    committed(signed).tx(executed).rejects();
}

#[test]
fn rejects_input_added_after_signing() {
    let signed = Tx::default();
    let executed = two_inputs(0);
    committed(signed).tx(executed).rejects();
}

#[test]
fn rejects_executing_index_change() {
    // The same two-input transaction, but the program runs at index 1 instead of signed index 0.
    let signed = two_inputs(0);
    let executed = two_inputs(1);
    committed(signed).tx(executed).rejects();
}
