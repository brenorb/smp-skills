mod common;
use common::{Env, Input, Output, Spend, Tx, pubkey, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");
const FIXED_KEY: &str = "0x9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964";
/// Epoch offset of the ceiling formula.
const BASE: u32 = 1_734_967_235;

/// The program with its fixed key replaced by test key 1, so the fixture can produce a valid
/// signature for it. Every acceptance case runs on this copy; rejections also run on the real source.
fn keyed() -> String {
    SOURCE.replace(FIXED_KEY, &pubkey(1))
}

/// Independent computation of H(G || T || E || BE32(i)) from native jets.
fn digest(env: &Env) -> [u8; 32] {
    let mut t = Vec::new();
    t.extend(env.jet("version"));
    t.extend(env.jet("inputs_hash"));
    t.extend(env.jet_at("output_hash", 0).unwrap_or_default());
    t.extend(env.jet("output_scripts_hash"));
    t.extend(env.jet("input_utxos_hash"));
    let t = sha256(&t);

    let mut message = Vec::new();
    message.extend(env.jet("genesis_block_hash"));
    message.extend(t);
    message.extend(env.jet("tap_env_hash"));
    message.extend(env.jet("current_index"));
    sha256(&message)
}

fn fee_out(asset: [u8; 32], amount: u64) -> Output {
    Output { asset, amount, script: vec![] }
}

/// Default transaction at lock time `locktime` whose zero-asset fee output pays `fee`.
fn tx_at(locktime: u32, fee: u64) -> Tx {
    Tx { locktime, outputs: vec![Output::default(), fee_out([0; 32], fee)], ..Default::default() }
}

/// Signature (@MSG1, test key 1) over the digest of `signed`, executed as `exec`.
fn pair<'a>(source: &str, signed: Tx, exec: Tx) -> Spend<'a> {
    Spend::new(source).witness("SIG", "@MSG1").signed_tx(signed).tx(exec).message(digest)
}

fn ok(tx: Tx) {
    pair(&keyed(), tx.clone(), tx).accepts();
}

fn no(tx: Tx) {
    pair(&keyed(), tx.clone(), tx).rejects();
}

// ---- acceptance -------------------------------------------------------------------------------

#[test]
fn accepts_fee_one_below_ceiling() {
    ok(tx_at(BASE + 1, 1000)); // ceiling 1001
}

#[test]
fn accepts_single_output_without_fee() {
    ok(Tx { locktime: BASE + 1, outputs: vec![Output::default()], ..Default::default() });
}

#[test]
fn accepts_fee_just_below_later_ceiling() {
    ok(tx_at(BASE + 3600, 4599)); // ceiling 4600
}

#[test]
fn accepts_fee_at_u64_range_for_max_lock_time() {
    ok(tx_at(u32::MAX, 2_000_000_000)); // ceiling 2_560_001_060, beyond u32 range
}

// ---- fee ceiling ------------------------------------------------------------------------------

#[test]
fn rejects_fee_equal_to_ceiling() {
    no(tx_at(BASE, 1000)); // elapsed 0, ceiling 1000
}

#[test]
fn rejects_fee_above_ceiling() {
    no(tx_at(BASE + 1, 1001));
}

#[test]
fn rejects_fee_equal_to_later_ceiling() {
    no(tx_at(BASE + 3600, 4600));
}

#[test]
fn rejects_fee_equal_to_max_lock_time_ceiling() {
    no(tx_at(u32::MAX, 2_560_001_060));
}

#[test]
fn sums_zero_asset_fee_outputs() {
    let mut below = tx_at(BASE + 1, 600);
    below.outputs.push(fee_out([0; 32], 300)); // 900 < 1001
    ok(below);

    let mut above = tx_at(BASE + 1, 600);
    above.outputs.push(fee_out([0; 32], 500)); // 1100 >= 1001
    no(above);
}

#[test]
fn ignores_fees_in_other_assets() {
    let mut tx = tx_at(BASE + 1, 1000);
    tx.outputs.push(fee_out([2; 32], 5_000_000));
    ok(tx);
}

#[test]
fn ignores_zero_asset_non_fee_outputs() {
    let mut tx = tx_at(BASE + 1, 1000);
    tx.outputs[0].asset = [0; 32];
    tx.outputs[0].amount = 5_000_000;
    ok(tx);
}

#[test]
fn rejects_missing_output_zero() {
    let mut tx = tx_at(BASE + 1, 0);
    tx.outputs.clear();
    no(tx);
}

// ---- lock time --------------------------------------------------------------------------------

#[test]
fn rejects_lock_time_below_epoch() {
    no(tx_at(BASE - 1, 1)); // elapsed would borrow
}

#[test]
fn rejects_zero_lock_time() {
    no(tx_at(0, 1));
}

#[test]
fn rejects_height_lock_time() {
    // Below 500000000 the effective absolute lock time is zero, so the ceiling borrows.
    no(tx_at(499_999_999, 1));
}

#[test]
fn final_sequence_disables_lock_time() {
    let mut tx = tx_at(BASE + 3600, 1000);
    tx.inputs[0].sequence = 0xffff_ffff;
    no(tx);

    ok(tx_at(BASE + 3600, 1000));
}

#[test]
fn lock_time_is_not_committed_by_signature() {
    // Signed at lock time BASE+10, executed at BASE+20 with the same fee: both pass.
    pair(&keyed(), tx_at(BASE + 10, 1000), tx_at(BASE + 20, 1000)).accepts();
}

// ---- signature --------------------------------------------------------------------------------

#[test]
fn rejects_invalid_signature() {
    let tx = tx_at(BASE + 1, 1000);
    Spend::new(&keyed()).witness("SIG", "@INVALID").tx(tx.clone()).message(digest).rejects();
}

#[test]
fn rejects_signature_by_other_key() {
    let tx = tx_at(BASE + 1, 1000);
    Spend::new(&keyed()).witness("SIG", "@MSG2").tx(tx).message(digest).rejects();
}

#[test]
fn rejects_signature_over_sig_all_hash() {
    let tx = tx_at(BASE + 1, 1000);
    Spend::new(&keyed()).witness("SIG", "@SIG1").tx(tx).message(digest).rejects();
}

#[test]
fn rejects_correct_signature_on_real_fixed_key_source() {
    // The real source binds 9bef...; test key 1 cannot satisfy it.
    let tx = tx_at(BASE + 1, 1000);
    pair(SOURCE, tx.clone(), tx).rejects();
}

// ---- coverage of the signed digest ------------------------------------------------------------

/// Base transaction with a third output that the digest does not cover beyond its script.
fn base_tx() -> Tx {
    let mut tx = tx_at(BASE + 10, 1000);
    tx.outputs.push(Output { asset: [1; 32], amount: 1, script: vec![0x53] });
    tx
}

#[test]
fn commits_to_output_zero_amount() {
    let mut exec = base_tx();
    exec.outputs[0].amount = 98_000;
    pair(&keyed(), base_tx(), exec).rejects();
}

#[test]
fn commits_to_output_zero_script() {
    let mut exec = base_tx();
    exec.outputs[0].script = vec![0x54];
    pair(&keyed(), base_tx(), exec).rejects();
}

#[test]
fn commits_to_output_zero_asset() {
    let mut exec = base_tx();
    exec.outputs[0].asset = [3; 32];
    pair(&keyed(), base_tx(), exec).rejects();
}

#[test]
fn does_not_commit_to_later_output_amount() {
    let mut exec = base_tx();
    exec.outputs[2].amount = 7;
    pair(&keyed(), base_tx(), exec).accepts();
}

#[test]
fn does_not_commit_to_later_output_asset() {
    let mut exec = base_tx();
    exec.outputs[2].asset = [4; 32];
    pair(&keyed(), base_tx(), exec).accepts();
}

#[test]
fn commits_to_later_output_script() {
    let mut exec = base_tx();
    exec.outputs[2].script = vec![0x55];
    pair(&keyed(), base_tx(), exec).rejects();
}

#[test]
fn commits_to_version() {
    let mut exec = base_tx();
    exec.version = 3;
    pair(&keyed(), base_tx(), exec).rejects();
}

#[test]
fn commits_to_input_sequence() {
    let mut exec = base_tx();
    exec.inputs[0].sequence = 0xffff_fffd;
    pair(&keyed(), base_tx(), exec).rejects();
}

#[test]
fn commits_to_input_utxo_amount() {
    let mut exec = base_tx();
    exec.inputs[0].amount = 200_000;
    pair(&keyed(), base_tx(), exec).rejects();
}

#[test]
fn commits_to_added_input() {
    let mut exec = base_tx();
    exec.inputs.push(Input { txid: [9; 32], ..Default::default() });
    pair(&keyed(), base_tx(), exec).rejects();
}

#[test]
fn commits_to_executing_index() {
    let mut signed = base_tx();
    signed.inputs.push(Input { txid: [9; 32], ..Default::default() });
    let mut exec = signed.clone();
    exec.index = 1;
    pair(&keyed(), signed.clone(), exec).rejects();
    pair(&keyed(), signed.clone(), signed).accepts();
}

#[test]
fn commits_to_genesis() {
    let mut exec = base_tx();
    exec.genesis = [1; 32];
    pair(&keyed(), base_tx(), exec).rejects();
}

#[test]
fn commits_to_internal_key() {
    let mut exec = base_tx();
    exec.internal_key = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
    pair(&keyed(), base_tx(), exec).rejects();
}
