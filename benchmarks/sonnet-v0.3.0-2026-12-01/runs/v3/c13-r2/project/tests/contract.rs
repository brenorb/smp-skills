mod common;
use common::{Env, Input, Output, Spend, Tx, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");
const FIXED_KEY: &str = "0x9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964";
const BASE_TIME: u32 = 1_734_967_235;
const NONFINAL: u32 = 0xffff_fffe;

/// Independent computation of the signed message from native jets.
fn digest(env: &Env) -> [u8; 32] {
    let mut t = env.jet("version");
    assert_eq!(t.len(), 4);
    t.extend(env.jet("inputs_hash"));
    t.extend(env.jet_at("output_hash", 0).unwrap_or(vec![0; 32]));
    t.extend(env.jet("output_scripts_hash"));
    t.extend(env.jet("input_utxos_hash"));
    assert_eq!(t.len(), 4 + 4 * 32);
    let t = sha256(&t);
    let mut m = env.jet("genesis_block_hash");
    m.extend(t);
    m.extend(env.jet("tap_env_hash"));
    m.extend(env.jet("current_index"));
    assert_eq!(m.len(), 32 * 3 + 4);
    sha256(&m)
}

/// The test source: the fixed key replaced by test key 1 (no test secret matches the fixed key).
fn test_source() -> String {
    let src = SOURCE.replace(FIXED_KEY, &common::pubkey(1));
    assert_ne!(src, SOURCE, "fixed key literal not found");
    src
}

fn zero_fee(amount: u64) -> Output {
    Output { asset: [0; 32], amount, script: vec![] }
}

/// A transaction with effective lock time `locktime` and `fee` of asset 0x00..00.
fn tx_at(locktime: u32, fee: u64) -> Tx {
    Tx {
        locktime,
        inputs: vec![
            Input { sequence: NONFINAL, ..Default::default() },
            Input { txid: [7; 32], sequence: NONFINAL, asset: [0; 32], amount: 10_000, ..Default::default() },
        ],
        outputs: vec![Output::default(), Output::fee(1_000), zero_fee(fee), Output { asset: [0; 32], amount: 10_000 - fee, script: vec![0x53] }],
        ..Default::default()
    }
}

fn spend(src: &str, tx: Tx) -> Spend<'_> {
    Spend::new(src).witness("SIGNATURE", "@MSG1").message(digest).tx(tx)
}

#[test]
fn fixed_key_is_not_a_test_key() {
    for i in 1..=8 {
        assert_ne!(common::pubkey(i), FIXED_KEY);
    }
    // The unmodified contract: a signature by test key 1 does not satisfy the fixed key.
    spend(SOURCE, tx_at(BASE_TIME, 0)).rejects();
}

#[test]
fn accepts_at_fee_boundaries() {
    let src = test_source();
    // elapsed = 0 -> ceiling 1000
    spend(&src, tx_at(BASE_TIME, 0)).accepts();
    spend(&src, tx_at(BASE_TIME, 999)).accepts();
    spend(&src, tx_at(BASE_TIME, 1000)).rejects();
    // elapsed = 500 -> ceiling 1500
    spend(&src, tx_at(BASE_TIME + 500, 1499)).accepts();
    spend(&src, tx_at(BASE_TIME + 500, 1500)).rejects();
    // max u32 lock time: ceiling = 1000 + (2^32-1 - BASE_TIME), no overflow
    let big = 1000 + (u32::MAX - BASE_TIME) as u64;
    let huge = |fee: u64| Tx {
        locktime: u32::MAX,
        inputs: vec![
            Input { sequence: NONFINAL, ..Default::default() },
            Input { txid: [7; 32], sequence: NONFINAL, asset: [0; 32], amount: big, ..Default::default() },
        ],
        outputs: vec![Output::default(), Output::fee(1_000), zero_fee(fee)],
        ..Default::default()
    };
    spend(&src, huge(big - 1)).accepts();
    spend(&src, huge(big)).rejects();
}

#[test]
fn fee_sums_all_zero_asset_fee_outputs() {
    let src = test_source();
    let mut tx = tx_at(BASE_TIME, 600);
    tx.outputs.push(zero_fee(399)); // total 999
    spend(&src, tx.clone()).accepts();
    tx.outputs.push(zero_fee(1)); // total 1000
    spend(&src, tx).rejects();
}

#[test]
fn other_asset_fees_are_ignored() {
    let src = test_source();
    let mut tx = tx_at(BASE_TIME, 0);
    tx.outputs[1] = Output::fee(5_000_000); // large fee in asset [1;32]
    spend(&src, tx).accepts();
}

#[test]
fn lock_time_below_base_rejects() {
    let src = test_source();
    spend(&src, tx_at(BASE_TIME - 1, 0)).rejects();
    spend(&src, tx_at(0, 0)).rejects();
}

#[test]
fn effective_lock_time_is_required() {
    let src = test_source();
    // All sequences final -> effective lock time 0 -> borrow rejects.
    let mut tx = tx_at(BASE_TIME + 10, 0);
    for i in &mut tx.inputs { i.sequence = 0xffff_ffff; }
    spend(&src, tx).rejects();
    // One nonfinal sequence (on another input) suffices.
    let mut tx = tx_at(BASE_TIME + 10, 0);
    tx.inputs[0].sequence = 0xffff_ffff;
    spend(&src, tx).accepts();
    // A height lock (< 500000000) gives effective time 0.
    spend(&src, tx_at(499_999_999, 0)).rejects();
}

#[test]
fn lock_time_is_not_signed() {
    let src = test_source();
    spend(&src, tx_at(BASE_TIME + 100, 0)).signed_tx(tx_at(BASE_TIME, 0)).accepts();
}

#[test]
fn wrong_signatures_reject() {
    let src = test_source();
    spend(&src, tx_at(BASE_TIME, 0)).witness("SIGNATURE", "@MSG2").rejects();
    spend(&src, tx_at(BASE_TIME, 0)).witness("SIGNATURE", "@INVALID").rejects();
    // Signature over sig_all_hash instead of the custom digest.
    Spend::new(&src).witness("SIGNATURE", "@SIG1").tx(tx_at(BASE_TIME, 0)).rejects();
    // Missing witness stops before execution.
    let r = Spend::new(&src).tx(tx_at(BASE_TIME, 0)).run();
    assert!(r.is_err());
}

#[test]
fn output0_is_required() {
    let src = test_source();
    let mut tx = tx_at(BASE_TIME, 0);
    tx.outputs.clear();
    spend(&src, tx).rejects();
}

fn check_committed(src: &str, change: impl Fn(&mut Tx)) {
    let base = tx_at(BASE_TIME, 0);
    let mut changed = base.clone();
    change(&mut changed);
    spend(src, changed.clone()).accepts(); // freshly signed variant is fine
    spend(src, changed).signed_tx(base).rejects();
}

fn check_uncommitted(src: &str, change: impl Fn(&mut Tx)) {
    let base = tx_at(BASE_TIME, 0);
    let mut changed = base.clone();
    change(&mut changed);
    spend(src, changed).signed_tx(base).accepts();
}

#[test]
fn signature_commitments() {
    let src = test_source();
    check_committed(&src, |t| t.version = 3);
    check_committed(&src, |t| t.outputs[0].amount = 98_000);
    check_committed(&src, |t| t.outputs[0].asset = [2; 32]);
    check_committed(&src, |t| t.outputs[0].script = vec![0x54]);
    check_committed(&src, |t| t.outputs[3].script = vec![0x55]);
    check_committed(&src, |t| t.outputs.push(Output { amount: 0, script: vec![0x56], ..Default::default() }));
    check_committed(&src, |t| t.inputs[1].sequence = 0xffff_fffd);
    check_committed(&src, |t| t.inputs[1].txid = [8; 32]);
    check_committed(&src, |t| t.inputs[1].amount = 10_001);
    check_committed(&src, |t| t.inputs[0].script = vec![0x51, 0x51]);
    check_committed(&src, |t| t.inputs.push(Input { txid: [9; 32], sequence: NONFINAL, ..Default::default() }));
    check_committed(&src, |t| t.genesis = [3; 32]);
    check_committed(&src, |t| t.internal_key = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
}

#[test]
fn current_index_is_committed() {
    let src = test_source();
    let base = tx_at(BASE_TIME, 0);
    let moved = Tx { index: 1, ..base.clone() };
    spend(&src, moved.clone()).accepts();
    spend(&src, moved).signed_tx(base).rejects();
}

#[test]
fn non_output0_amounts_and_assets_are_not_signed() {
    let src = test_source();
    check_uncommitted(&src, |t| t.outputs[3].amount = 5);
    check_uncommitted(&src, |t| t.outputs[3].asset = [4; 32]);
    check_uncommitted(&src, |t| t.outputs[1].amount = 2_000);
    // fee in asset 0 changes too (within the ceiling)
    check_uncommitted(&src, |t| t.outputs[2].amount = 999);
    // issuance on an input is not committed by this digest
    check_uncommitted(&src, |t| t.inputs[1].issuance = Some(1));
}
