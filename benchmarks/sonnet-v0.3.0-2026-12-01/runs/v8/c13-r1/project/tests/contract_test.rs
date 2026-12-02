mod common;
use common::{Env, Input, Output, Spend, Tx, pubkey, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");
const KEY: &str = "9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964";
const T0: u32 = 1_734_967_235;
const ZERO: [u8; 32] = [0; 32];

// The fixed key's secret is unknown: for signed paths swap it for test key 1.
fn testable() -> String {
    assert!(SOURCE.contains(KEY));
    SOURCE.replace(&format!("0x{KEY}"), &pubkey(1))
}

fn digest(env: &Env) -> [u8; 32] {
    let mut t = env.jet("version");
    t.extend(env.jet("inputs_hash"));
    t.extend(env.jet_at("output_hash", 0).unwrap());
    t.extend(env.jet("output_scripts_hash"));
    t.extend(env.jet("input_utxos_hash"));
    let t = sha256(&t);
    let mut m = env.jet("genesis_block_hash");
    m.extend(t);
    m.extend(env.jet("tap_env_hash"));
    m.extend(env.jet("current_index"));
    sha256(&m)
}

fn tx(locktime: u32, fee: u64) -> Tx {
    Tx {
        locktime,
        inputs: vec![Input { asset: ZERO, ..Default::default() }],
        outputs: vec![
            Output { asset: ZERO, amount: 100_000 - fee, ..Default::default() },
            Output { asset: ZERO, ..Output::fee(fee) },
        ],
        ..Default::default()
    }
}

fn run(src: &str, signed: Tx, exec: Tx) -> Spend<'_> {
    Spend::new(src).witness("SIGNATURE", "@MSG1").message(digest).signed_tx(signed).tx(exec)
}

fn ok(t: Tx) { let s = testable(); run(&s, t.clone(), t).accepts(); }
fn bad(t: Tx) { let s = testable(); run(&s, t.clone(), t).rejects(); }

#[test]
fn fixed_key_is_literal_in_source() {
    assert!(SOURCE.contains(KEY));
}

#[test]
fn fee_ceiling_boundaries() {
    ok(tx(T0, 999));
    bad(tx(T0, 1000));
    bad(tx(T0, 1001));
    ok(tx(T0 + 1, 1000));
    bad(tx(T0 + 1, 1001));
    ok(tx(T0 + 500, 1499));
    bad(tx(T0 + 500, 1500));
}

#[test]
fn lock_time_before_start_borrows() {
    bad(tx(T0 - 1, 0));
    bad(tx(500_000_000, 0));
    bad(tx(0, 0));
}

#[test]
fn height_locktime_is_not_a_time() {
    // below 500000000 is a height: effective lock time is zero, so borrow
    bad(tx(499_999_999, 0));
}

#[test]
fn final_sequences_zero_the_lock() {
    let mut t = tx(T0 + 10, 0);
    t.inputs[0].sequence = 0xffff_ffff;
    bad(t);
}

#[test]
fn max_locktime_no_overflow() {
    let big = |fee: u64| {
        let mut t = tx(u32::MAX, 0);
        t.inputs[0].amount = 10_000_000_000;
        t.outputs[0].amount = 1;
        t.outputs[1] = Output { asset: ZERO, ..Output::fee(fee) };
        t
    };
    let ceiling = 1000 + (u32::MAX - T0) as u64;
    ok(big(ceiling - 1));
    bad(big(ceiling));
}

#[test]
fn only_zero_asset_fee_counts() {
    // fee paid in another asset is not counted
    let t = Tx {
        locktime: T0,
        inputs: vec![Input::default()],
        outputs: vec![Output::default(), Output::fee(50_000)],
        ..Default::default()
    };
    let s = testable();
    run(&s, t.clone(), t).accepts();
}

#[test]
fn missing_output0_rejected() {
    let t = Tx { locktime: T0 + 10, outputs: vec![], inputs: vec![Input { asset: ZERO, ..Default::default() }], ..Default::default() };
    let s = testable();
    // digest computed with a zero placeholder for the missing output hash
    let lenient = |env: &Env| {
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
    };
    Spend::new(&s).witness("SIGNATURE", "@MSG1").message(lenient).tx(t).rejects();
}

#[test]
fn bad_signature_rejected() {
    let s = testable();
    Spend::new(&s).witness("SIGNATURE", "@INVALID").message(digest).tx(tx(T0, 10)).rejects();
    // the real fixed key cannot be satisfied by test key 1
    Spend::new(SOURCE).witness("SIGNATURE", "@MSG1").message(digest).tx(tx(T0, 10)).rejects();
    // plain sig_all signature is not the custom digest
    Spend::new(&s).witness("SIGNATURE", "@SIG1").tx(tx(T0, 10)).rejects();
}

#[test]
fn signature_omits_locktime_and_other_outputs() {
    let s = testable();
    // lock time not committed
    run(&s, tx(T0 + 5, 10), tx(T0 + 900, 10)).accepts();
    // fee amount / payment amount of output1 not committed
    let mut richer = tx(T0 + 5, 10);
    richer.outputs[1].amount = 700;
    run(&s, tx(T0 + 5, 10), richer).accepts();
    // extra output with different asset/amount not committed? only scripts: same script set required
    let mut more = tx(T0 + 5, 10);
    more.outputs.push(Output { asset: ZERO, amount: 0, ..Default::default() });
    run(&s, tx(T0 + 5, 10), more).rejects(); // scripts hash changes
    // output1 amount change with same scripts
    let mut alt = tx(T0 + 5, 10);
    alt.outputs[1] = Output { asset: ZERO, ..Output::fee(20) };
    run(&s, tx(T0 + 5, 10), alt).accepts();
}

#[test]
fn signature_commits_to_output0_scripts_inputs_utxos_version() {
    let s = testable();
    let base = tx(T0 + 5, 10);
    let mut o0 = base.clone();
    o0.outputs[0].amount -= 1;
    run(&s, base.clone(), o0).rejects();
    let mut sc = base.clone();
    sc.outputs[0].script = vec![0x53];
    run(&s, base.clone(), sc).rejects();
    let mut sc1 = base.clone();
    sc1.outputs[1].script = vec![0x54];
    run(&s, base.clone(), sc1).rejects();
    let mut inp = base.clone();
    inp.inputs.push(Input { txid: [9; 32], asset: ZERO, ..Default::default() });
    run(&s, base.clone(), inp).rejects();
    let mut seq = base.clone();
    seq.inputs[0].sequence = 0xfffffffd;
    run(&s, base.clone(), seq).rejects();
    let mut amt = base.clone();
    amt.inputs[0].amount += 1;
    run(&s, base.clone(), amt).rejects();
    let mut ver = base.clone();
    ver.version = 1;
    run(&s, base.clone(), ver).rejects();
    let mut gen_ = base.clone();
    gen_.genesis = [7; 32];
    run(&s, base.clone(), gen_).rejects();
    let mut idx = base.clone();
    idx.inputs.push(Input { txid: [9; 32], asset: ZERO, ..Default::default() });
    let mut idx2 = idx.clone();
    idx2.index = 1;
    run(&s, idx, idx2).rejects();
}
