mod common;

use common::{Env, Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::elements::{SurjectionProof, Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");
/// The fixed signer key in the contract source.
const FIXED_KEY: &str = "0x9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964";
/// Subtracted from the lock time to form the elapsed time.
const T0: u32 = 1734967235;
const ZERO_ASSET: [u8; 32] = [0; 32];
const ALT_INTERNAL_KEY: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";

/// The source with the fixed key replaced by test key 1, so the positive paths can be signed.
fn source() -> String {
    assert!(SOURCE.contains(FIXED_KEY), "fixed key literal missing from source");
    SOURCE.replace(FIXED_KEY, &common::pubkey(1))
}

/// Expected digest, built from native jets without the contract's code:
/// H(G || H(BE32(V) || inputs_hash || out0 || output_scripts_hash || input_utxos_hash) || E || BE32(i)).
fn expected(env: &Env, out0: Vec<u8>) -> [u8; 32] {
    let mut t = env.jet("version");
    t.extend(env.jet("inputs_hash"));
    t.extend(out0);
    t.extend(env.jet("output_scripts_hash"));
    t.extend(env.jet("input_utxos_hash"));
    let mut d = env.jet("genesis_block_hash");
    d.extend(sha256(&t));
    d.extend(env.jet("tap_env_hash"));
    d.extend(env.jet("current_index"));
    sha256(&d)
}

fn digest(env: &Env) -> [u8; 32] {
    expected(env, env.jet_at("output_hash", 0).expect("output 0 present"))
}

/// Spend with the test-key-1 signature over the contract's digest.
fn spend() -> Spend<'static> {
    Spend::new(&source()).witness("SIG", "@MSG1").message(digest)
}

fn fee(amount: u64) -> Output {
    Output { asset: ZERO_ASSET, amount, script: vec![] }
}

fn with_outputs(locktime: u32, outputs: Vec<Output>) -> Tx {
    Tx { locktime, outputs, ..Default::default() }
}

fn default_outputs(fee_amount: u64) -> Vec<Output> {
    vec![Output::default(), fee(fee_amount)]
}

fn confidential_output2(tx: &mut Transaction, _utxos: &mut Vec<ElementsUtxo>) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let point = |prefix: &str| hex::decode(format!("{prefix}{x}")).unwrap();
    tx.output[2].asset = confidential::Asset::from_commitment(&point("0a")).unwrap();
    tx.output[2].value = confidential::Value::from_commitment(&point("08")).unwrap();
    tx.output[2].nonce = confidential::Nonce::from_commitment(&point("02")).unwrap();
    let proof = [vec![1, 0, 1], vec![0x11; 64]].concat();
    tx.output[2].witness.surjection_proof = SurjectionProof::from_slice(&proof).unwrap();
}

/// Base transaction with a third output that carries a script, so its amount and asset are free.
fn three_outputs(fee_amount: u64) -> Vec<Output> {
    vec![
        Output::default(),
        fee(fee_amount),
        Output { asset: [2; 32], amount: 5, script: vec![0x54] },
    ]
}

// ---------- Fee ceiling: acceptance at and below the bound ----------

#[test]
fn accepts_fee_below_ceiling_at_base_time() {
    // t = T0, elapsed 0, ceiling 1000.
    spend().tx(with_outputs(T0, default_outputs(999))).accepts();
}

#[test]
fn accepts_zero_fee_at_base_time() {
    spend().tx(Tx::locktime(T0)).accepts();
}

#[test]
fn accepts_fee_below_ceiling_after_500_seconds() {
    // ceiling 1500
    spend().tx(with_outputs(T0 + 500, default_outputs(1499))).accepts();
}

#[test]
fn accepts_fee_below_ceiling_at_u32_max_lock_time() {
    // elapsed 2560000060, ceiling 2560001060
    spend().tx(with_outputs(u32::MAX, default_outputs(2_560_001_059))).accepts();
}

#[test]
fn accepts_when_only_other_asset_fees_are_large() {
    // Fee output in asset [1; 32] is not part of the zero-asset ceiling.
    let outputs = vec![Output::default(), Output { asset: [1; 32], amount: 5_000_000, script: vec![] }];
    spend().tx(with_outputs(T0, outputs)).accepts();
}

#[test]
fn accepts_sum_of_zero_asset_fee_outputs_below_ceiling() {
    let outputs = vec![Output::default(), fee(600), fee(399)];
    spend().tx(with_outputs(T0, outputs)).accepts();
}

#[test]
fn accepts_when_any_nonfinal_input_enables_the_lock_time() {
    // Input 0 is final, input 1 is nonfinal: t = T0 + 700, ceiling 1700.
    let inputs = vec![Input { sequence: 0xffff_ffff, ..Default::default() }, Input::default()];
    let tx = Tx { locktime: T0 + 700, inputs, outputs: default_outputs(1699), ..Default::default() };
    spend().tx(tx).accepts();
}

// ---------- Fee ceiling: rejection at and above the bound ----------

#[test]
fn rejects_fee_equal_to_ceiling_at_base_time() {
    spend().tx(with_outputs(T0, default_outputs(1000))).rejects();
}

#[test]
fn rejects_fee_equal_to_ceiling_after_500_seconds() {
    spend().tx(with_outputs(T0 + 500, default_outputs(1500))).rejects();
}

#[test]
fn rejects_fee_equal_to_ceiling_at_u32_max_lock_time() {
    spend().tx(with_outputs(u32::MAX, default_outputs(2_560_001_060))).rejects();
}

#[test]
fn rejects_summed_zero_asset_fees_at_ceiling() {
    let outputs = vec![Output::default(), fee(600), fee(400)];
    spend().tx(with_outputs(T0, outputs)).rejects();
}

#[test]
fn rejects_lock_time_below_base_by_one() {
    // Borrow in t - 1734967235.
    spend().tx(Tx::locktime(T0 - 1)).rejects();
}

#[test]
fn rejects_without_a_time_lock() {
    // Lock time 0 and a height lock both yield effective time 0, which borrows.
    spend().tx(Tx::locktime(0)).rejects();
    spend().tx(Tx::locktime(100)).rejects();
}

#[test]
fn rejects_when_all_inputs_are_final() {
    // Final sequences disable the absolute time lock, so t = 0.
    let inputs = vec![Input { sequence: 0xffff_ffff, ..Default::default() }];
    let tx = Tx { locktime: T0 + 1000, inputs, ..Default::default() };
    spend().tx(tx).rejects();
}

// ---------- Signature: key and witness ----------

#[test]
fn rejects_signature_from_another_key() {
    spend().witness("SIG", "@MSG2").tx(Tx::locktime(T0)).rejects();
}

#[test]
fn rejects_signature_over_sig_all_hash() {
    spend().witness("SIG", "@SIG1").tx(Tx::locktime(T0)).rejects();
}

#[test]
fn rejects_invalid_signature() {
    spend().witness("SIG", "@INVALID").tx(Tx::locktime(T0)).rejects();
}

// ---------- Signature coverage ----------

#[test]
fn signature_covers_output0_amount() {
    let base = Tx::locktime(T0);
    let changed = with_outputs(T0, vec![Output { amount: 98_999, ..Default::default() }, fee(1000)]);
    spend().signed_tx(base).tx(changed).rejects();
}

#[test]
fn signature_covers_output0_script() {
    let base = Tx::locktime(T0);
    let changed = with_outputs(T0, vec![Output { script: vec![0x53], ..Default::default() }, fee(1000)]);
    spend().signed_tx(base).tx(changed).rejects();
}

#[test]
fn signature_covers_output_scripts() {
    let base = with_outputs(T0, three_outputs(500));
    let mut changed = three_outputs(500);
    changed[2].script = vec![0x55];
    spend().signed_tx(base).tx(with_outputs(T0, changed)).rejects();
}

#[test]
fn accepts_when_other_output_amount_and_asset_change() {
    let base = with_outputs(T0, three_outputs(500));
    let mut changed = three_outputs(500);
    changed[2] = Output { asset: [3; 32], amount: 7_000, script: vec![0x54] };
    spend().signed_tx(base).tx(with_outputs(T0, changed)).accepts();
}

#[test]
fn accepts_when_other_output_becomes_confidential() {
    let base = with_outputs(T0, three_outputs(500));
    let changed = Tx { edit: Some(confidential_output2), ..with_outputs(T0, three_outputs(500)) };
    spend().signed_tx(base).tx(changed).accepts();
}

#[test]
fn signature_covers_input_utxo_amount() {
    let base = Tx::locktime(T0);
    let changed = Tx { inputs: vec![Input { amount: 100_001, ..Default::default() }], ..Tx::locktime(T0) };
    spend().signed_tx(base).tx(changed).rejects();
}

#[test]
fn signature_covers_input_sequence() {
    // Still nonfinal, so the lock time is unchanged; only inputs_hash differs.
    let base = Tx::locktime(T0);
    let changed = Tx { inputs: vec![Input { sequence: 0xffff_fffd, ..Default::default() }], ..Tx::locktime(T0) };
    spend().signed_tx(base).tx(changed).rejects();
}

#[test]
fn signature_covers_version() {
    let base = Tx::locktime(T0);
    let changed = Tx { version: 1, ..Tx::locktime(T0) };
    spend().signed_tx(base).tx(changed).rejects();
}

#[test]
fn signature_covers_genesis() {
    let base = Tx::locktime(T0);
    let changed = Tx { genesis: [7; 32], ..Tx::locktime(T0) };
    spend().signed_tx(base).tx(changed).rejects();
}

#[test]
fn signature_covers_executing_index() {
    let two = vec![Input::default(), Input { txid: [9; 32], ..Default::default() }];
    let base = Tx { inputs: two.clone(), ..Tx::locktime(T0) };
    let changed = Tx { inputs: two.clone(), index: 1, ..Tx::locktime(T0) };
    spend().signed_tx(base.clone()).tx(changed).rejects();
    spend().tx(Tx { inputs: two, index: 1, ..Tx::locktime(T0) }).accepts();
    spend().tx(base).accepts();
}

#[test]
fn signature_covers_tap_environment() {
    let base = Tx::locktime(T0);
    let changed = Tx { internal_key: ALT_INTERNAL_KEY, ..Tx::locktime(T0) };
    spend().signed_tx(base).tx(changed).rejects();
}

#[test]
fn rejects_missing_output0() {
    // The signature is valid over the digest that uses zeros for output 0, so only the
    // existence requirement can reject.
    let zero_out0 = Spend::new(&source())
        .witness("SIG", "@MSG1")
        .message(|env| expected(env, vec![0; 32]))
        .tx(with_outputs(T0, vec![]));
    zero_out0.rejects();
}

// ---------- The fixed key in the real source ----------

#[test]
fn real_source_rejects_signature_from_test_key() {
    // The real fixed key is not one of the test keys, so a test-key signature must be rejected.
    Spend::new(SOURCE).witness("SIG", "@MSG1").message(digest).tx(Tx::locktime(T0)).rejects();
}
