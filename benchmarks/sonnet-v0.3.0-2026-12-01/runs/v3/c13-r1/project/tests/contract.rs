mod common;
use common::{Env, Input, Output, Spend, Tx, sha256};

const REAL: &str = include_str!("../simf/contract.simf");
const KEY: &str = "0x9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964";
const T0: u32 = 1_734_967_235;

fn source() -> String {
    // No test key equals the fixed key; substitute key 1 only for positive-path tests.
    assert!(REAL.contains(KEY));
    REAL.replace(KEY, &common::pubkey(1))
}

fn digest(env: &Env) -> [u8; 32] {
    let mut b = env.jet("version");
    b.extend(env.jet("inputs_hash"));
    b.extend(env.jet_at("output_hash", 0).unwrap_or(vec![0; 32]));
    b.extend(env.jet("output_scripts_hash"));
    b.extend(env.jet("input_utxos_hash"));
    let t = sha256(&b);
    let mut m = env.jet("genesis_block_hash");
    m.extend(t);
    m.extend(env.jet("tap_env_hash"));
    m.extend(env.jet("current_index"));
    sha256(&m)
}

/// Fee output in the zero (policy) asset.
fn zfee(amount: u64) -> Output {
    Output { asset: [0; 32], amount, script: vec![] }
}

fn out0() -> Output {
    Output { amount: 99_000, ..Default::default() }
}

fn tx(locktime: u32, fee: u64) -> Tx {
    Tx { locktime, outputs: vec![out0(), zfee(fee)], ..Tx::sequence(0) }
}

fn ok(src: &str, t: Tx) {
    Spend::new(src).witness("SIG", "@MSG1").message(digest).tx(t).accepts();
}
fn bad(src: &str, t: Tx) {
    Spend::new(src).witness("SIG", "@MSG1").message(digest).tx(t).rejects();
}

#[test]
fn fee_below_ceiling_accepted() {
    let s = source();
    ok(&s, tx(T0, 999));
    ok(&s, tx(T0, 0));
    ok(&s, tx(T0 + 500, 1499));
    ok(&s, tx(T0 + 500, 1));
}

#[test]
fn fee_at_or_above_ceiling_rejected() {
    let s = source();
    bad(&s, tx(T0, 1000));
    bad(&s, tx(T0, 1001));
    bad(&s, tx(T0 + 500, 1500));
    bad(&s, tx(T0 + 500, 1_000_000));
}

#[test]
fn multiple_zero_asset_fee_outputs_sum() {
    let s = source();
    let two = |a, b| Tx { locktime: T0, outputs: vec![out0(), zfee(a), zfee(b)], ..Tx::sequence(0) };
    ok(&s, two(500, 499));
    bad(&s, two(500, 500));
}

#[test]
fn lock_time_borrow_rejected() {
    let s = source();
    bad(&s, tx(T0 - 1, 0));
    bad(&s, tx(500_000_000, 0));
}

#[test]
fn final_sequence_gives_zero_locktime_rejected() {
    let s = source();
    let t = Tx {
        locktime: T0 + 5,
        outputs: vec![out0(), zfee(0)],
        ..Tx::sequence(0xffff_ffff)
    };
    bad(&s, t);
}

#[test]
fn height_locktime_rejected() {
    bad(&source(), tx(100, 0));
}

#[test]
fn max_elapsed_no_overflow() {
    let s = source();
    ok(&s, tx(u32::MAX, 5_000));
    let elapsed = (u32::MAX - T0) as u64;
    ok(&s, tx(u32::MAX, 999 + elapsed));
    bad(&s, tx(u32::MAX, 1000 + elapsed));
}

#[test]
fn missing_output0_rejected() {
    let s = source();
    bad(&s, Tx { locktime: T0 + 10, outputs: vec![], ..Tx::sequence(0) });
}

#[test]
fn other_asset_fee_not_counted() {
    let s = source();
    let other = Output { asset: [7; 32], amount: 50_000, script: vec![] };
    let t = Tx { locktime: T0, outputs: vec![out0(), zfee(999), other], ..Tx::sequence(0) };
    ok(&s, t);
}

#[test]
fn signature_checks() {
    let s = source();
    Spend::new(&s).witness("SIG", "@INVALID").message(digest).tx(tx(T0, 1)).rejects();
    Spend::new(&s).witness("SIG", "@MSG2").message(digest).tx(tx(T0, 1)).rejects();
    // a sig_all_hash signature is not the custom digest
    Spend::new(&s).witness("SIG", "@SIG1").tx(tx(T0, 1)).rejects();
    // the real fixed key is none of the test keys
    Spend::new(REAL).witness("SIG", "@MSG1").message(digest).tx(tx(T0, 1)).rejects();
}

#[test]
fn signed_fields() {
    let s = source();
    let base = tx(T0 + 100, 10);
    let sp = || Spend::new(&s).witness("SIG", "@MSG1").message(digest).signed_tx(base.clone());
    sp().tx(base.clone()).accepts();
    // lock time and fee amount are not signed
    sp().tx(tx(T0 + 200, 10)).accepts();
    sp().tx(tx(T0 + 100, 500)).accepts();
    // output0 is signed
    let amt = Tx { outputs: vec![Output { amount: 98_000, ..Default::default() }, zfee(10)], ..base.clone() };
    sp().tx(amt).rejects();
    // output scripts are signed
    let extra = Tx { outputs: vec![out0(), zfee(10), Output { amount: 5, ..Default::default() }], ..base.clone() };
    sp().tx(extra).rejects();
    // other outputs' amounts/assets are not signed (scripts unchanged)
    let other_asset = Tx { outputs: vec![out0(), Output { asset: [5; 32], amount: 77, script: vec![] }], ..base.clone() };
    sp().tx(other_asset).accepts();
    // version, inputs, index are signed
    sp().tx(Tx { version: 1, ..base.clone() }).rejects();
    let more = Tx { inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }], ..base.clone() };
    sp().tx(more).rejects();
    let idx = Tx { index: 1, inputs: vec![Input::default(), Input::default()], ..base.clone() };
    sp().tx(idx).rejects();
}
