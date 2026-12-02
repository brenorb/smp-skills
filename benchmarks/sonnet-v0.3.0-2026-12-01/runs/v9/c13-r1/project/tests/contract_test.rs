mod common;
use common::{pubkey, sha256, Env, Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
const FIXED_KEY: &str = "0x9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964";
const T0: u32 = 1734967235;
const ZERO: [u8; 32] = [0; 32];
const OTHER: [u8; 32] = [1; 32];

/// The contract with the fixed key replaced by test key 1 (whose secret we know).
fn test_source() -> String {
    assert!(SOURCE.contains(FIXED_KEY));
    SOURCE.replace(FIXED_KEY, &pubkey(1))
}

/// Independent digest: H(G || H(BE32(V) || inputs || out0 || out_scripts || utxos) || E || BE32(i)).
fn digest(env: &Env) -> [u8; 32] {
    let mut t = env.jet("version");
    t.extend(env.jet("inputs_hash"));
    t.extend(env.jet_at("output_hash", 0).unwrap_or(vec![0; 32]));
    t.extend(env.jet("output_scripts_hash"));
    t.extend(env.jet("input_utxos_hash"));
    let t = sha256(&t);
    let mut m = env.jet("genesis_block_hash");
    m.extend(t);
    m.extend(env.jet("tap_env_hash"));
    m.extend(env.jet("current_index"));
    sha256(&m)
}

/// L-BTC-like (asset 0) transaction with the given lock time and asset-0 fee.
fn tx(locktime: u32, fee: u64) -> Tx {
    Tx {
        locktime,
        inputs: vec![Input { asset: ZERO, amount: fee + 99_000, ..Default::default() }],
        outputs: vec![
            Output { asset: ZERO, amount: 99_000, ..Default::default() },
            Output { asset: ZERO, ..Output::fee(fee) },
        ],
        ..Default::default()
    }
}

fn spend<'a>(src: &'a str, t: Tx) -> Spend<'a> {
    Spend::new(src).witness("SIGNATURE", "@MSG1").message(digest).tx(t)
}

// ---------- acceptance and fee-ceiling boundaries ----------

#[test]
fn accepts_at_start_time_below_base_ceiling() {
    let s = test_source();
    spend(&s, tx(T0, 999)).accepts();
    spend(&s, tx(T0, 0)).accepts();
    spend(&s, tx(T0, 1000)).rejects(); // strict: fee == ceiling rejects
}

#[test]
fn ceiling_grows_with_lock_time() {
    let s = test_source();
    spend(&s, tx(T0 + 500, 1499)).accepts();
    spend(&s, tx(T0 + 500, 1500)).rejects();
    spend(&s, tx(T0 + 1, 1000)).accepts();
    spend(&s, tx(T0 + 1, 1001)).rejects();
}

#[test]
fn max_lock_time_no_overflow() {
    let s = test_source();
    let ceiling = 1000u64 + (u32::MAX - T0) as u64;
    spend(&s, tx(u32::MAX, ceiling - 1)).accepts();
    spend(&s, tx(u32::MAX, ceiling)).rejects();
}

#[test]
fn lock_time_before_start_rejects() {
    let s = test_source();
    spend(&s, tx(T0 - 1, 0)).rejects(); // borrow
    spend(&s, tx(0, 0)).rejects();
    spend(&s, tx(499_999_999, 0)).rejects(); // height unit: effective time is zero
    spend(&s, tx(500_000_000, 0)).rejects();
}

#[test]
fn final_sequences_make_lock_time_zero() {
    let s = test_source();
    let mut t = tx(T0 + 500, 0);
    t.inputs[0].sequence = 0xffff_ffff;
    spend(&s, t.clone()).rejects();
    // another nonfinal input re-enables the lock time
    t.inputs.push(Input { txid: [9; 32], asset: ZERO, amount: 0, sequence: 0xffff_fffe, ..Default::default() });
    spend(&s, t).accepts();
}

#[test]
fn fees_are_summed_and_other_assets_ignored() {
    let s = test_source();
    // two asset-0 fee outputs summing to 1000 at elapsed 0 -> reject; 999 -> accept
    let mut t = tx(T0, 500);
    t.outputs.push(Output { asset: ZERO, ..Output::fee(500) });
    spend(&s, t).rejects();
    let mut t = tx(T0, 500);
    t.outputs.push(Output { asset: ZERO, ..Output::fee(499) });
    spend(&s, t).accepts();
    // a huge fee in another asset does not count
    let mut t = tx(T0, 999);
    t.inputs.push(Input { txid: [9; 32], asset: OTHER, amount: 1_000_000, ..Default::default() });
    t.outputs.push(Output { asset: OTHER, ..Output::fee(1_000_000) });
    spend(&s, t).accepts();
}

// ---------- signature ----------

#[test]
fn signature_must_be_valid_for_fixed_key() {
    let s = test_source();
    spend(&s, tx(T0, 0)).witness("SIGNATURE", "@MSG2").rejects();
    spend(&s, tx(T0, 0)).witness("SIGNATURE", "@INVALID").rejects();
    spend(&s, tx(T0, 0)).witness("SIGNATURE", "@SIG1").rejects(); // sig_all_hash is not the digest
    // the unmodified contract uses the fixed key, so test key 1 cannot spend
    spend(SOURCE, tx(T0, 0)).rejects();
}

#[test]
fn output0_required() {
    let s = test_source();
    let mut t = tx(T0, 0);
    t.outputs.clear();
    spend(&s, t).rejects();
}

// ---------- what the digest commits to ----------

fn covered(changed: Tx) {
    let s = test_source();
    spend(&s, changed).signed_tx(tx(T0 + 100, 500)).rejects();
}
fn uncovered(changed: Tx) {
    let s = test_source();
    spend(&s, changed).signed_tx(tx(T0 + 100, 500)).accepts();
}

#[test]
fn digest_is_bound_to_signed_fields() {
    let base = || tx(T0 + 100, 500);
    uncovered(base());
    covered(Tx { version: 3, ..base() });
    let mut t = base(); t.inputs[0].sequence = 0xffff_fffd; covered(t);
    let mut t = base(); t.inputs[0].txid = [3; 32]; covered(t);
    let mut t = base(); t.inputs[0].amount = 100_001; covered(t);
    let mut t = base(); t.inputs[0].script = vec![0x53]; covered(t);
    let mut t = base(); t.inputs[0].annex = Some(vec![1, 2]); covered(t);
    let mut t = base(); t.outputs[0].amount = 1; covered(t);
    let mut t = base(); t.outputs[0].asset = OTHER; covered(t);
    let mut t = base(); t.outputs[0].script = vec![0x53]; covered(t);
    let mut t = base(); t.outputs[1].script = vec![0x53]; covered(t);
    let mut t = base(); t.outputs.push(Output::default()); covered(t); // output scripts list changes
    covered(Tx { genesis: [5; 32], ..base() });
    covered(Tx { internal_key: "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798", ..base() });
    let mut t = base();
    t.inputs.push(Input { txid: [9; 32], asset: ZERO, amount: 0, ..Default::default() });
    covered(t);
}

#[test]
fn digest_omits_lock_time_and_non_script_fields_of_other_outputs() {
    let base = || tx(T0 + 100, 500);
    uncovered(Tx { locktime: T0 + 200, ..base() });
    uncovered(Tx { locktime: T0 + 2000, ..base() });
    let mut t = base(); t.outputs[1].amount = 400; uncovered(t);
    let mut t = base(); t.outputs[1].asset = OTHER; uncovered(t); // fee now in other asset
    // but lock time still feeds the fee check
    // the same signature still fails the fee ceiling when lock time / fee change
    let mut t = base(); t.locktime = T0; t.outputs[1].amount = 1000; covered(t);
    let mut t = base(); t.locktime = T0; t.outputs[1].amount = 999; uncovered(t);
}

#[test]
fn current_index_is_committed() {
    let s = test_source();
    let two = || {
        let mut t = tx(T0, 0);
        t.inputs.push(Input { txid: [9; 32], asset: ZERO, amount: 0, ..Default::default() });
        t
    };
    // signed for index 0, executed at index 1
    spend(&s, Tx { index: 1, ..two() }).signed_tx(two()).rejects();
    spend(&s, Tx { index: 1, ..two() }).accepts();
}
