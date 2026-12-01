//! Acceptance/rejection execution tests for the three-branch offer covenant.
//! Every rejection must come from program execution, not from compilation,
//! argument or witness parsing.
mod common;

use common::{Failure, Input, Output, Tx, asset_hex, run};

const SOURCE: &str = include_str!("../simf/contract.simf");

const COL: u8 = 0x11;
const PREM: u8 = 0x22;
const SET: u8 = 0x33;
const OTHER: u8 = 0x44;
const EXPIRY: u32 = 1_700_000_000;

const SIG_USER: &str = "@SIG1"; // key 1 is the configured user key
const SIG_WRONG: &str = "@SIG2";
const SIG_INVALID: &str = "@INVALID";

fn reserve() -> Vec<u8> {
    vec![0x6a, 0x01]
}

fn other() -> Vec<u8> {
    vec![0x6a, 0x02]
}

/// Deployment parameters: M = COLLATERAL_PER_CONTRACT, P = PREMIUM_PER_COLLATERAL.
fn params(m: u64, p: u64) -> Vec<(&'static str, String)> {
    vec![
        ("COLLATERAL_ASSET", asset_hex(COL)),
        ("PREMIUM_ASSET", asset_hex(PREM)),
        ("SETTLEMENT_ASSET", asset_hex(SET)),
        ("COLLATERAL_PER_CONTRACT", m.to_string()),
        ("PREMIUM_PER_COLLATERAL", p.to_string()),
        ("EXPIRY_TIME", EXPIRY.to_string()),
        ("USER_PUBLIC_KEY", "@PK1".to_string()),
    ]
}

fn std_params() -> Vec<(&'static str, String)> {
    params(10, 3)
}

fn input(script: Vec<u8>, asset: u8, amount: u64) -> Input {
    Input { script, asset, amount }
}

fn output(script: Vec<u8>, asset: u8, amount: u64) -> Output {
    Output { script, asset, amount }
}

fn accept(result: Result<(), Failure>) {
    if let Err(e) = result {
        panic!("expected acceptance, got {e:?}");
    }
}

fn reject(result: Result<(), Failure>) {
    match result {
        Ok(()) => panic!("expected rejection, got acceptance"),
        Err(e) => assert_eq!(e.stage, "execution", "rejection must come from execution: {e:?}"),
    }
}

fn run_path(p: &[(&str, String)], path: &str, sig: &str, tx: &Tx) -> Result<(), Failure> {
    run(SOURCE, p, &[("PATH", path), ("USER_SIG", sig)], tx)
}

fn run_swap(p: &[(&str, String)], c: u64, change: bool, tx: &Tx) -> Result<(), Failure> {
    run_path(p, &format!("Left(({c}, {change}))"), SIG_INVALID, tx)
}

fn run_withdraw(p: &[(&str, String)], sig: &str, tx: &Tx) -> Result<(), Failure> {
    run_path(p, "Right(Left(()))", sig, tx)
}

fn run_reclaim(p: &[(&str, String)], sig: &str, tx: &Tx) -> Result<(), Failure> {
    run_path(p, "Right(Right(()))", sig, tx)
}

/// Two reserve inputs with the same script: collateral at 0, premium at 1.
fn swap_tx(c_available: u64, p_available: u64, outputs: Vec<Output>) -> Tx {
    Tx {
        inputs: vec![
            input(reserve(), COL, c_available),
            input(reserve(), PREM, p_available),
        ],
        outputs,
        ..Tx::default()
    }
}

/// Swap-with-change output layout: 0/1 change, 2 settlement, 3 collateral, 4 premium.
fn change_outputs(c: u64, p: u64, c_change: u64, p_change: u64, s: u64) -> Vec<Output> {
    vec![
        output(reserve(), COL, c_change),
        output(reserve(), PREM, p_change),
        output(reserve(), SET, s),
        output(other(), COL, c),
        output(other(), PREM, p),
    ]
}

/// Swap-without-change output layout: 0 settlement, 1 collateral, 2 premium.
fn no_change_outputs(c: u64, p: u64, s: u64) -> Vec<Output> {
    vec![
        output(reserve(), SET, s),
        output(other(), COL, c),
        output(other(), PREM, p),
    ]
}

// ---------- Swap with change ----------

#[test]
fn swap_change_accepts_canonical_exchange() {
    // c=4, p=4*3=12, reserves 10 / 50.
    let tx = swap_tx(10, 50, change_outputs(4, 12, 6, 38, 40));
    accept(run_swap(&std_params(), 4, true, &tx));
}

#[test]
fn swap_change_accepts_zero_reserve_change() {
    // c=10 consumes all collateral; p=30 consumes all premium.
    let tx = swap_tx(10, 30, change_outputs(10, 30, 0, 0, 100));
    accept(run_swap(&std_params(), 10, true, &tx));
}

#[test]
fn swap_change_accepts_when_user_signature_is_invalid() {
    // Swap never verifies the user signature.
    let tx = swap_tx(10, 50, change_outputs(4, 12, 6, 38, 40));
    accept(run_path(&std_params(), "Left((4, true))", SIG_INVALID, &tx));
}

#[test]
fn swap_change_accepts_after_expiry_time() {
    let mut tx = swap_tx(10, 50, change_outputs(4, 12, 6, 38, 40));
    tx.locktime = 2_000_000_000;
    accept(run_swap(&std_params(), 4, true, &tx));
}

#[test]
fn swap_change_accepts_reserve_index_one() {
    let mut tx = swap_tx(10, 50, change_outputs(4, 12, 6, 38, 40));
    tx.index = 1;
    accept(run_swap(&std_params(), 4, true, &tx));
}

#[test]
fn swap_change_rejects_current_index_two() {
    let mut tx = swap_tx(10, 50, change_outputs(4, 12, 6, 38, 40));
    tx.inputs.push(input(other(), OTHER, 1));
    tx.index = 2;
    reject(run_swap(&std_params(), 4, true, &tx));
}

#[test]
fn swap_change_rejects_premium_not_equal_to_product() {
    // Output premium 13 != 4*3; change consistent with 13 so only the relation fails.
    let tx = swap_tx(10, 50, change_outputs(4, 13, 6, 37, 40));
    reject(run_swap(&std_params(), 4, true, &tx));
}

#[test]
fn swap_change_rejects_settlement_amount_not_c_times_multiplier() {
    let tx = swap_tx(10, 50, change_outputs(4, 12, 6, 38, 41));
    reject(run_swap(&std_params(), 4, true, &tx));
}

#[test]
fn swap_change_rejects_settlement_with_nonzero_remainder() {
    // 45 / 10 = (4, 5): quotient matches c but remainder is nonzero.
    let tx = swap_tx(10, 50, change_outputs(4, 12, 6, 38, 45));
    reject(run_swap(&std_params(), 4, true, &tx));
}

#[test]
fn swap_change_rejects_settlement_with_other_script() {
    let mut outputs = change_outputs(4, 12, 6, 38, 40);
    outputs[2].script = other();
    reject(run_swap(&std_params(), 4, true, &swap_tx(10, 50, outputs)));
}

#[test]
fn swap_change_rejects_collateral_change_borrow() {
    // c_available=3 < c=4 borrows.
    let tx = swap_tx(3, 50, change_outputs(4, 12, 0, 38, 40));
    reject(run_swap(&std_params(), 4, true, &tx));
}

#[test]
fn swap_change_rejects_premium_change_borrow() {
    // p_available=11 < p=12 borrows.
    let tx = swap_tx(10, 11, change_outputs(4, 12, 6, 0, 40));
    reject(run_swap(&std_params(), 4, true, &tx));
}

#[test]
fn swap_change_rejects_wrong_change_output_amount() {
    let tx = swap_tx(10, 50, change_outputs(4, 12, 5, 38, 40));
    reject(run_swap(&std_params(), 4, true, &tx));
}

#[test]
fn swap_change_rejects_collateral_change_with_wrong_asset() {
    let mut outputs = change_outputs(4, 12, 6, 38, 40);
    outputs[0].asset = OTHER;
    reject(run_swap(&std_params(), 4, true, &swap_tx(10, 50, outputs)));
}

#[test]
fn swap_change_rejects_reserve_change_script_mismatch() {
    let mut outputs = change_outputs(4, 12, 6, 38, 40);
    outputs[1].script = other();
    reject(run_swap(&std_params(), 4, true, &swap_tx(10, 50, outputs)));
}

#[test]
fn swap_change_rejects_mismatched_reserve_scripts() {
    let mut tx = swap_tx(10, 50, change_outputs(4, 12, 6, 38, 40));
    tx.inputs[1].script = other();
    reject(run_swap(&std_params(), 4, true, &tx));
}

#[test]
fn swap_ignores_input_asset_ids() {
    // Input asset IDs are not compared to collateral/premium in swap.
    let tx = Tx {
        inputs: vec![
            input(reserve(), OTHER, 10),
            input(reserve(), OTHER, 50),
        ],
        outputs: change_outputs(4, 12, 6, 38, 40),
        ..Tx::default()
    };
    accept(run_swap(&std_params(), 4, true, &tx));
}

#[test]
fn swap_rejects_product_wrapping_into_low_limb() {
    // M=1, P=3, c=2^63: 3*2^63 >= 2^64. Low limb 2^63 must not pass as the premium.
    let c: u64 = 1 << 63;
    let tx = swap_tx(c, c, change_outputs(c, c, 0, 0, c));
    reject(run_swap(&params(1, 3), c, true, &tx));
}

#[test]
fn swap_accepts_product_within_64_bits() {
    // M=1, P=3, c=2^62: product 3*2^62 < 2^64.
    let c: u64 = 1 << 62;
    let p: u64 = 3 * c;
    let tx = swap_tx(c, p, change_outputs(c, p, 0, 0, c));
    accept(run_swap(&params(1, 3), c, true, &tx));
}

// ---------- Swap, zero multipliers ----------

#[test]
fn swap_zero_premium_multiplier_requires_zero_premium() {
    let tx = swap_tx(10, 50, change_outputs(4, 0, 6, 50, 40));
    accept(run_swap(&params(10, 0), 4, true, &tx));

    let tx = swap_tx(10, 50, change_outputs(4, 1, 6, 49, 40));
    reject(run_swap(&params(10, 0), 4, true, &tx));
}

#[test]
fn swap_zero_settlement_multiplier_requires_zero_c_and_s() {
    // div_mod_64(s, 0) = (0, s): only c=0, s=0 passes.
    let tx = swap_tx(10, 50, change_outputs(0, 0, 10, 50, 0));
    accept(run_swap(&params(0, 3), 0, true, &tx));

    let tx = swap_tx(10, 50, change_outputs(0, 0, 10, 50, 5));
    reject(run_swap(&params(0, 3), 0, true, &tx));
}

// ---------- Swap without change ----------

#[test]
fn swap_no_change_accepts_full_consumption() {
    let tx = swap_tx(4, 12, no_change_outputs(4, 12, 40));
    accept(run_swap(&std_params(), 4, false, &tx));
}

#[test]
fn swap_no_change_accepts_index_one() {
    let mut tx = swap_tx(4, 12, no_change_outputs(4, 12, 40));
    tx.index = 1;
    accept(run_swap(&std_params(), 4, false, &tx));
}

#[test]
fn swap_no_change_rejects_partial_exchange() {
    // c=3 but collateral available is 4: no-change requires c == c_available.
    let tx = swap_tx(4, 12, no_change_outputs(3, 9, 30));
    reject(run_swap(&std_params(), 3, false, &tx));
}

#[test]
fn swap_no_change_rejects_premium_not_equal_to_product() {
    // Premium available 13 != 4*3.
    let tx = swap_tx(4, 13, no_change_outputs(4, 13, 40));
    reject(run_swap(&std_params(), 4, false, &tx));
}

#[test]
fn swap_no_change_rejects_wrong_settlement_amount() {
    let tx = swap_tx(4, 12, no_change_outputs(4, 12, 30));
    reject(run_swap(&std_params(), 4, false, &tx));
}

// ---------- Settlement withdrawal ----------

/// Input 0 is settlement 40; input 1 is another settlement UTXO that is not consumed.
fn withdraw_tx() -> Tx {
    Tx {
        inputs: vec![input(reserve(), SET, 40), input(reserve(), SET, 15)],
        outputs: vec![output(other(), SET, 40)],
        ..Tx::default()
    }
}

#[test]
fn withdraw_accepts_valid_signature_without_consuming_other_utxos() {
    accept(run_withdraw(&std_params(), SIG_USER, &withdraw_tx()));
}

#[test]
fn withdraw_accepts_output_at_any_script() {
    let mut tx = withdraw_tx();
    tx.outputs[0].script = reserve();
    accept(run_withdraw(&std_params(), SIG_USER, &tx));
}

#[test]
fn withdraw_rejects_wrong_key_signature() {
    reject(run_withdraw(&std_params(), SIG_WRONG, &withdraw_tx()));
}

#[test]
fn withdraw_rejects_invalid_signature() {
    reject(run_withdraw(&std_params(), SIG_INVALID, &withdraw_tx()));
}

#[test]
fn withdraw_rejects_output_amount_mismatch() {
    let mut tx = withdraw_tx();
    tx.outputs[0].amount = 41;
    reject(run_withdraw(&std_params(), SIG_USER, &tx));
}

#[test]
fn withdraw_rejects_output_asset_mismatch() {
    let mut tx = withdraw_tx();
    tx.outputs[0].asset = COL;
    reject(run_withdraw(&std_params(), SIG_USER, &tx));
}

#[test]
fn withdraw_rejects_input_not_settlement_asset() {
    let mut tx = withdraw_tx();
    tx.inputs[0].asset = COL;
    reject(run_withdraw(&std_params(), SIG_USER, &tx));
}

#[test]
fn withdraw_rejects_current_index_one() {
    let mut tx = withdraw_tx();
    tx.index = 1;
    reject(run_withdraw(&std_params(), SIG_USER, &tx));
}

#[test]
fn withdraw_rejects_output_altered_after_signing() {
    let mut tx = withdraw_tx();
    tx.tamper_output_after_signing = Some(0);
    reject(run_withdraw(&std_params(), SIG_USER, &tx));
}

// ---------- Expiry reclaim ----------

/// Collateral 10 at input 0, premium 30 at input 1; locktime at expiry; non-final sequence.
fn reclaim_tx() -> Tx {
    Tx {
        locktime: EXPIRY,
        inputs: vec![input(reserve(), COL, 10), input(reserve(), PREM, 30)],
        outputs: vec![output(other(), COL, 10), output(other(), PREM, 30)],
        ..Tx::default()
    }
}

#[test]
fn reclaim_accepts_at_expiry_with_user_signature() {
    accept(run_reclaim(&std_params(), SIG_USER, &reclaim_tx()));
}

#[test]
fn reclaim_accepts_after_expiry() {
    let mut tx = reclaim_tx();
    tx.locktime = EXPIRY + 1;
    accept(run_reclaim(&std_params(), SIG_USER, &tx));
}

#[test]
fn reclaim_accepts_without_ratio_relation() {
    let tx = Tx {
        locktime: EXPIRY,
        inputs: vec![input(reserve(), COL, 7), input(reserve(), PREM, 1)],
        outputs: vec![output(other(), COL, 7), output(other(), PREM, 1)],
        ..Tx::default()
    };
    accept(run_reclaim(&std_params(), SIG_USER, &tx));
}

#[test]
fn reclaim_accepts_current_index_one() {
    let mut tx = reclaim_tx();
    tx.index = 1;
    accept(run_reclaim(&std_params(), SIG_USER, &tx));
}

#[test]
fn reclaim_rejects_before_expiry() {
    let mut tx = reclaim_tx();
    tx.locktime = EXPIRY - 1;
    reject(run_reclaim(&std_params(), SIG_USER, &tx));
}

#[test]
fn reclaim_rejects_height_locktime_below_expiry_time_threshold() {
    // Raw locktime 100 is a height lock, so the effective time lock is zero.
    let mut tx = reclaim_tx();
    tx.locktime = 100;
    reject(run_reclaim(&std_params(), SIG_USER, &tx));
}

#[test]
fn reclaim_rejects_final_sequence_disabling_locktime() {
    let mut tx = reclaim_tx();
    tx.sequence = 0xffff_ffff;
    reject(run_reclaim(&std_params(), SIG_USER, &tx));
}

#[test]
fn reclaim_rejects_wrong_key_signature() {
    reject(run_reclaim(&std_params(), SIG_WRONG, &reclaim_tx()));
}

#[test]
fn reclaim_rejects_invalid_signature() {
    reject(run_reclaim(&std_params(), SIG_INVALID, &reclaim_tx()));
}

#[test]
fn reclaim_rejects_premium_input_script_mismatch() {
    let mut tx = reclaim_tx();
    tx.inputs[1].script = other();
    reject(run_reclaim(&std_params(), SIG_USER, &tx));
}

#[test]
fn reclaim_rejects_collateral_output_amount_mismatch() {
    let mut tx = reclaim_tx();
    tx.outputs[0].amount = 9;
    reject(run_reclaim(&std_params(), SIG_USER, &tx));
}

#[test]
fn reclaim_rejects_collateral_input_with_settlement_asset() {
    let mut tx = reclaim_tx();
    tx.inputs[0].asset = SET;
    reject(run_reclaim(&std_params(), SIG_USER, &tx));
}

#[test]
fn reclaim_rejects_current_index_two() {
    let mut tx = reclaim_tx();
    tx.inputs.push(input(other(), OTHER, 1));
    tx.index = 2;
    reject(run_reclaim(&std_params(), SIG_USER, &tx));
}
