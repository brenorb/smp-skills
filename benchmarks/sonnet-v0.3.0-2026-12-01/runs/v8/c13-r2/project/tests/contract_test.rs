mod common;
use common::{pubkey, sha256, Env, Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
const KEY: &str = "9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964";
const T0: u32 = 1_734_967_235;

fn digest(env: &Env) -> [u8; 32] {
    let mut t = env.jet("version");
    t.extend(env.jet("inputs_hash"));
    t.extend(env.jet_at("output_hash", 0).unwrap());
    t.extend(env.jet("output_scripts_hash"));
    t.extend(env.jet("input_utxos_hash"));
    let mut m = env.jet("genesis_block_hash");
    m.extend(sha256(&t));
    m.extend(env.jet("tap_env_hash"));
    m.extend(env.jet("current_index"));
    sha256(&m)
}

fn spend<'a>() -> Spend<'a> {
    let src = Box::leak(SOURCE.replace(KEY, pubkey(1).trim_start_matches("0x")).into_boxed_str());
    Spend::new(src).witness("SIGNATURE", "@MSG1").message(digest)
}

fn fee_out(asset: [u8; 32], amount: u64) -> Output {
    Output { asset, amount, script: vec![] }
}

fn tx(locktime: u32, fee: u64) -> Tx {
    Tx { locktime, outputs: vec![Output::default(), fee_out([0; 32], fee)], ..Default::default() }
}

#[test]
fn source_has_fixed_key() {
    assert!(SOURCE.contains(KEY));
}

#[test]
fn accepts_below_ceiling() {
    // elapsed 1 -> ceiling 1001
    spend().tx(tx(T0 + 1, 1000)).accepts();
    spend().tx(tx(T0 + 1, 0)).accepts();
    spend().tx(tx(T0 + 501, 1500)).accepts();
}

#[test]
fn rejects_fee_at_or_above_ceiling() {
    spend().tx(tx(T0 + 1, 1001)).rejects();
    spend().tx(tx(T0, 1000)).rejects();
    spend().tx(tx(T0 + 501, 1501)).rejects();
    spend().tx(tx(T0, 1001)).rejects();
}

#[test]
fn boundary_zero_elapsed() {
    spend().tx(tx(T0, 999)).accepts();
}

#[test]
fn rejects_locktime_before_start() {
    spend().tx(tx(T0 - 1, 0)).rejects();
    spend().tx(tx(0, 0)).rejects(); // effective time zero: borrow
    spend().tx(tx(499_999_999, 0)).rejects(); // a height, not a time
}

#[test]
fn final_sequences_make_lock_zero() {
    let t = Tx { inputs: vec![Input { sequence: 0xffff_ffff, ..Default::default() }], ..tx(T0 + 100, 0) };
    spend().tx(t).rejects();
}

#[test]
fn non_final_other_input_makes_lock_effective() {
    let t = Tx {
        inputs: vec![Input { sequence: 0xffff_ffff, ..Default::default() }, Input { txid: [9; 32], ..Default::default() }],
        ..tx(T0 + 100, 50)
    };
    spend().tx(t.clone()).signed_tx(t).accepts();
}

#[test]
fn other_asset_fees_not_counted() {
    let t = Tx {
        locktime: T0 + 1,
        outputs: vec![Output::default(), fee_out([0; 32], 1000), fee_out([1; 32], 1_000_000)],
        ..Default::default()
    };
    spend().tx(t).accepts();
}

#[test]
fn multiple_zero_asset_fees_sum() {
    let t = Tx {
        locktime: T0 + 1,
        outputs: vec![Output::default(), fee_out([0; 32], 600), fee_out([0; 32], 401)],
        ..Default::default()
    };
    spend().tx(t).rejects();
}

#[test]
fn requires_output0() {
    let t = Tx { locktime: T0 + 1, outputs: vec![], ..Default::default() };
    // Sign the same digest with an all-zero stand-in for the missing output hash, so only the
    // missing output0 can cause rejection (all else, including fee 0 < 1001, is satisfied).
    spend()
        .message(|env: &Env| {
            let mut t = env.jet("version");
            t.extend(env.jet("inputs_hash"));
            t.extend([0u8; 32]);
            t.extend(env.jet("output_scripts_hash"));
            t.extend(env.jet("input_utxos_hash"));
            let mut m = env.jet("genesis_block_hash");
            m.extend(sha256(&t));
            m.extend(env.jet("tap_env_hash"));
            m.extend(env.jet("current_index"));
            sha256(&m)
        })
        .tx(t)
        .rejects();
}

#[test]
fn wrong_signatures_rejected() {
    spend().witness("SIGNATURE", "@SIG1").tx(tx(T0 + 1, 0)).rejects(); // sig_all, not custom digest
    spend().witness("SIGNATURE", "@MSG2").tx(tx(T0 + 1, 0)).rejects();
    spend().witness("SIGNATURE", "@INVALID").tx(tx(T0 + 1, 0)).rejects();
}

#[test]
fn signature_commits_to_selected_fields() {
    let base = tx(T0 + 1, 0);
    // output 0 changes
    let mut t = base.clone();
    t.outputs[0].amount = 5;
    spend().signed_tx(base.clone()).tx(t).rejects();
    // output script changes (output1)
    let mut t = base.clone();
    t.outputs[1].script = vec![0x53];
    spend().signed_tx(base.clone()).tx(t).rejects();
    // version
    let t = Tx { version: 1, ..base.clone() };
    spend().signed_tx(base.clone()).tx(t).rejects();
    // inputs
    let t = Tx { inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }], ..base.clone() };
    spend().signed_tx(base.clone()).tx(t).rejects();
    // spent utxo amount
    let t = Tx { inputs: vec![Input { amount: 7, ..Default::default() }], ..base.clone() };
    spend().signed_tx(base.clone()).tx(t).rejects();
}

#[test]
fn signature_does_not_commit_to_lock_time_or_other_outputs() {
    let signed = tx(T0 + 1, 0);
    // locktime omitted from signature
    spend().signed_tx(signed.clone()).tx(tx(T0 + 400, 100)).accepts();
    // other output amounts / assets may change (scripts unchanged)
    let mut t = signed.clone();
    t.outputs[1].amount = 900;
    spend().signed_tx(signed.clone()).tx(t).accepts();
    let mut t = signed.clone();
    t.outputs[1].asset = [0; 32];
    t.outputs[1].amount = 10;
    spend().signed_tx(signed.clone()).tx(t).accepts();
}
