mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Asset IDs (explicit 32-byte values).
const COLLATERAL: [u8; 32] = [0x11; 32];
const PREMIUM: [u8; 32] = [0x22; 32];
const SETTLEMENT: [u8; 32] = [0x33; 32];
const OTHER: [u8; 32] = [0x44; 32];

// Deployment parameters used by the default spend.
const COLLATERAL_PER_CONTRACT: u64 = 7;
const PREMIUM_PER_COLLATERAL: u64 = 3;
const EXPIRY: u32 = 1_700_000_000;
// Sample key A (x-only generator point), the user key for these tests.
const USER_KEY_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";

// Reserve scripts and recipient scripts (distinct script bytes -> distinct hashes).
const S: &[u8] = &[0x51];
const R: &[u8] = &[0x52];
const Q: &[u8] = &[0x53];

fn hex32(bytes: [u8; 32]) -> String {
    format!("0x{}", hex::encode(bytes))
}

fn spend<'a>(selector: &str) -> Spend<'a> {
    Spend::new(SOURCE)
        .param("COLLATERAL_ASSET", &hex32(COLLATERAL))
        .param("PREMIUM_ASSET", &hex32(PREMIUM))
        .param("SETTLEMENT_ASSET", &hex32(SETTLEMENT))
        .param("COLLATERAL_PER_CONTRACT", &COLLATERAL_PER_CONTRACT.to_string())
        .param("PREMIUM_PER_COLLATERAL", &PREMIUM_PER_COLLATERAL.to_string())
        .param("EXPIRY_TIME", &EXPIRY.to_string())
        .param("USER_PUBLIC_KEY", USER_KEY_A)
        .witness("SELECTOR", selector)
        .witness("USER_SIGHASH_ALL", "@SIG1")
}

fn swap_sel(c: u64, change: bool) -> String {
    format!("Left(({c},{change}))")
}
const WITHDRAW: &str = "Right(Left(()))";
const RECLAIM: &str = "Right(Right(()))";

fn input(asset: [u8; 32], amount: u64, script: &[u8]) -> Input {
    Input { asset, amount, script: script.to_vec(), ..Default::default() }
}

fn output(asset: [u8; 32], amount: u64, script: &[u8]) -> Output {
    Output { asset, amount, script: script.to_vec() }
}

// Swap outputs with change: 0 collateral change, 1 premium change, 2 settlement,
// 3 collateral to taker, 4 premium to taker.
fn swap_change_outputs(c_change: u64, p_change: u64, s: u64, c: u64, p: u64) -> Vec<Output> {
    vec![
        output(COLLATERAL, c_change, S),
        output(PREMIUM, p_change, S),
        output(SETTLEMENT, s, S),
        output(COLLATERAL, c, R),
        output(PREMIUM, p, R),
    ]
}

// Valid swap with change: c=5 of 10 collateral, p=15 of 30 premium, s=35.
fn swap_change_tx() -> Tx {
    Tx {
        inputs: vec![input(COLLATERAL, 10, S), input(PREMIUM, 30, S)],
        outputs: swap_change_outputs(5, 15, 35, 5, 15),
        ..Default::default()
    }
}

// Valid swap without change: c=10 (all), p=30 (all), s=70.
fn swap_nochange_tx() -> Tx {
    Tx {
        inputs: vec![input(COLLATERAL, 10, S), input(PREMIUM, 30, S)],
        outputs: vec![
            output(SETTLEMENT, 70, S),
            output(COLLATERAL, 10, R),
            output(PREMIUM, 30, R),
        ],
        ..Default::default()
    }
}

// Valid settlement withdrawal: spends one settlement UTXO and leaves another untouched.
fn withdraw_tx() -> Tx {
    Tx {
        inputs: vec![input(SETTLEMENT, 50, S), input(SETTLEMENT, 20, S)],
        outputs: vec![output(SETTLEMENT, 50, R)],
        ..Default::default()
    }
}

// Valid expiry reclaim at exactly EXPIRY.
fn reclaim_tx() -> Tx {
    Tx {
        locktime: EXPIRY,
        inputs: vec![input(COLLATERAL, 10, S), input(PREMIUM, 30, S)],
        outputs: vec![output(COLLATERAL, 10, R), output(PREMIUM, 30, Q)],
        ..Default::default()
    }
}

// ---------- sanity ----------

#[test]
fn sample_user_key_is_test_key_one() {
    assert_eq!(common::pubkey(1), USER_KEY_A);
}

// ---------- swap: acceptance ----------

#[test]
fn swap_with_change_accepts_at_index_0() {
    // Swap does not verify a signature: an invalid one must still be accepted.
    spend(&swap_sel(5, true)).tx(swap_change_tx()).witness("USER_SIGHASH_ALL", "@INVALID").accepts();
    spend(&swap_sel(5, true)).tx(swap_change_tx()).accepts();
}

#[test]
fn swap_with_change_accepts_at_index_1() {
    spend(&swap_sel(5, true)).tx(Tx { index: 1, ..swap_change_tx() }).accepts();
}

#[test]
fn swap_without_change_accepts() {
    spend(&swap_sel(10, false)).tx(swap_nochange_tx()).accepts();
    spend(&swap_sel(10, false)).tx(Tx { index: 1, ..swap_nochange_tx() }).accepts();
}

#[test]
fn swap_zero_change_accepts() {
    let tx = Tx {
        inputs: vec![input(COLLATERAL, 10, S), input(PREMIUM, 30, S)],
        outputs: swap_change_outputs(0, 0, 70, 10, 30),
        ..Default::default()
    };
    spend(&swap_sel(10, true)).tx(tx).accepts();
}

#[test]
fn swap_is_not_time_restricted() {
    // Before expiry, at expiry, and after expiry.
    for locktime in [0, EXPIRY - 1, EXPIRY, EXPIRY + 1000] {
        spend(&swap_sel(5, true)).tx(Tx { locktime, ..swap_change_tx() }).accepts();
    }
}

#[test]
fn swap_zero_multiplier_accepts_zero_settlement() {
    // With multiplier 0, div_mod_64 returns (0, s): c=0 and s=0 is the only accepted case.
    let tx = Tx {
        inputs: vec![input(COLLATERAL, 10, S), input(PREMIUM, 30, S)],
        outputs: swap_change_outputs(10, 30, 0, 0, 0),
        ..Default::default()
    };
    spend(&swap_sel(0, true)).param("COLLATERAL_PER_CONTRACT", "0").tx(tx).accepts();
}

// ---------- swap: rejection ----------

#[test]
fn swap_index_2_rejects() {
    let mut tx = swap_change_tx();
    tx.inputs.push(input(OTHER, 1, S));
    spend(&swap_sel(5, true)).tx(Tx { index: 2, ..tx }).rejects();
}

#[test]
fn swap_input1_script_differs_rejects() {
    let mut tx = swap_change_tx();
    tx.inputs[1].script = R.to_vec();
    spend(&swap_sel(5, true)).tx(tx).rejects();
}

#[test]
fn swap_missing_input1_rejects() {
    let mut tx = swap_change_tx();
    tx.inputs.truncate(1);
    spend(&swap_sel(5, true)).tx(tx).rejects();
}

#[test]
fn swap_change_output0_wrong_amount_rejects() {
    let mut tx = swap_change_tx();
    tx.outputs[0].amount = 6;
    spend(&swap_sel(5, true)).tx(tx).rejects();
}

#[test]
fn swap_change_output0_wrong_asset_rejects() {
    let mut tx = swap_change_tx();
    tx.outputs[0].asset = OTHER;
    spend(&swap_sel(5, true)).tx(tx).rejects();
}

#[test]
fn swap_change_output0_wrong_script_rejects() {
    let mut tx = swap_change_tx();
    tx.outputs[0].script = R.to_vec();
    spend(&swap_sel(5, true)).tx(tx).rejects();
}

#[test]
fn swap_change_output1_wrong_amount_rejects() {
    let mut tx = swap_change_tx();
    tx.outputs[1].amount = 14;
    spend(&swap_sel(5, true)).tx(tx).rejects();
}

#[test]
fn swap_change_output1_wrong_asset_rejects() {
    let mut tx = swap_change_tx();
    tx.outputs[1].asset = COLLATERAL;
    spend(&swap_sel(5, true)).tx(tx).rejects();
}

#[test]
fn swap_change_output1_wrong_script_rejects() {
    let mut tx = swap_change_tx();
    tx.outputs[1].script = R.to_vec();
    spend(&swap_sel(5, true)).tx(tx).rejects();
}

#[test]
fn swap_collateral_borrow_rejects() {
    // c=11 > c_available=10 while p=33 == p_available: only the collateral subtraction borrows.
    let tx = Tx {
        inputs: vec![input(COLLATERAL, 10, S), input(PREMIUM, 33, S)],
        outputs: swap_change_outputs(0, 0, 77, 11, 33),
        ..Default::default()
    };
    spend(&swap_sel(11, true)).tx(tx).rejects();
}

#[test]
fn swap_premium_borrow_rejects() {
    // p=15 > p_available=14 while c=5 is covered.
    let tx = Tx {
        inputs: vec![input(COLLATERAL, 10, S), input(PREMIUM, 14, S)],
        outputs: swap_change_outputs(5, 0, 35, 5, 15),
        ..Default::default()
    };
    spend(&swap_sel(5, true)).tx(tx).rejects();
}

#[test]
fn swap_premium_high_limb_rejects() {
    // c=2^63, multiplier 1 (so s = c is representable). p = 3*2^63 needs 65 bits; its low
    // limb is 2^63. The values below are consistent with that wrapped low limb, so only the
    // high-limb check can reject.
    let c: u64 = 1 << 63;
    let p_low: u64 = 1 << 63;
    let tx = Tx {
        inputs: vec![input(COLLATERAL, u64::MAX, S), input(PREMIUM, p_low + 5, S)],
        outputs: swap_change_outputs(u64::MAX - c, 5, c, c, p_low),
        ..Default::default()
    };
    spend(&swap_sel(c, true))
        .param("COLLATERAL_PER_CONTRACT", "1")
        .tx(tx)
        .rejects();
}

#[test]
fn swap_nochange_collateral_mismatch_rejects() {
    let tx = Tx {
        inputs: vec![input(COLLATERAL, 10, S), input(PREMIUM, 27, S)],
        outputs: vec![output(SETTLEMENT, 63, S), output(COLLATERAL, 9, R), output(PREMIUM, 27, R)],
        ..Default::default()
    };
    spend(&swap_sel(9, false)).tx(tx).rejects();
}

#[test]
fn swap_nochange_premium_mismatch_rejects() {
    let tx = Tx {
        inputs: vec![input(COLLATERAL, 10, S), input(PREMIUM, 31, S)],
        outputs: vec![output(SETTLEMENT, 70, S), output(COLLATERAL, 10, R), output(PREMIUM, 30, R)],
        ..Default::default()
    };
    spend(&swap_sel(10, false)).tx(tx).rejects();
}

#[test]
fn swap_nochange_settlement_script_wrong_rejects() {
    let mut tx = swap_nochange_tx();
    tx.outputs[0].script = R.to_vec();
    spend(&swap_sel(10, false)).tx(tx).rejects();
}

#[test]
fn swap_nochange_recipient_wrong_amount_rejects() {
    let mut tx = swap_nochange_tx();
    tx.outputs[2].amount = 29;
    spend(&swap_sel(10, false)).tx(tx).rejects();
}

#[test]
fn swap_settlement_not_multiple_rejects() {
    // 36 / 7 = (5, 1): remainder must be zero.
    let mut tx = swap_change_tx();
    tx.outputs[2].amount = 36;
    spend(&swap_sel(5, true)).tx(tx).rejects();
}

#[test]
fn swap_settlement_wrong_collateral_quotient_rejects() {
    // 42 / 7 = (6, 0) but c = 5.
    let mut tx = swap_change_tx();
    tx.outputs[2].amount = 42;
    spend(&swap_sel(5, true)).tx(tx).rejects();
}

#[test]
fn swap_settlement_wrong_asset_rejects() {
    let mut tx = swap_change_tx();
    tx.outputs[2].asset = COLLATERAL;
    spend(&swap_sel(5, true)).tx(tx).rejects();
}

#[test]
fn swap_settlement_wrong_script_rejects() {
    let mut tx = swap_change_tx();
    tx.outputs[2].script = R.to_vec();
    spend(&swap_sel(5, true)).tx(tx).rejects();
}

#[test]
fn swap_zero_multiplier_nonzero_settlement_rejects() {
    // div_mod_64(1, 0) = (0, 1): remainder 1 is not zero.
    let tx = Tx {
        inputs: vec![input(COLLATERAL, 10, S), input(PREMIUM, 30, S)],
        outputs: swap_change_outputs(10, 30, 1, 0, 0),
        ..Default::default()
    };
    spend(&swap_sel(0, true)).param("COLLATERAL_PER_CONTRACT", "0").tx(tx).rejects();
}

#[test]
fn swap_recipient_collateral_amount_wrong_rejects() {
    let mut tx = swap_change_tx();
    tx.outputs[3].amount = 4;
    spend(&swap_sel(5, true)).tx(tx).rejects();
}

#[test]
fn swap_recipient_premium_asset_wrong_rejects() {
    let mut tx = swap_change_tx();
    tx.outputs[4].asset = COLLATERAL;
    spend(&swap_sel(5, true)).tx(tx).rejects();
}

#[test]
fn swap_missing_premium_recipient_output_rejects() {
    let mut tx = swap_change_tx();
    tx.outputs.pop();
    spend(&swap_sel(5, true)).tx(tx).rejects();
}

// ---------- settlement withdrawal ----------

#[test]
fn withdraw_accepts() {
    spend(WITHDRAW).tx(withdraw_tx()).accepts();
}

#[test]
fn withdraw_accepts_at_any_time_and_output_script() {
    let mut tx = withdraw_tx();
    tx.outputs[0].script = Q.to_vec();
    spend(WITHDRAW).tx(Tx { locktime: EXPIRY + 5, ..tx }).accepts();
}

#[test]
fn withdraw_wrong_signature_rejects() {
    spend(WITHDRAW).tx(withdraw_tx()).witness("USER_SIGHASH_ALL", "@SIG2").rejects();
}

#[test]
fn withdraw_invalid_signature_rejects() {
    spend(WITHDRAW).tx(withdraw_tx()).witness("USER_SIGHASH_ALL", "@INVALID").rejects();
}

#[test]
fn withdraw_at_index_1_rejects() {
    spend(WITHDRAW).tx(Tx { index: 1, ..withdraw_tx() }).rejects();
}

#[test]
fn withdraw_output_amount_wrong_rejects() {
    let mut tx = withdraw_tx();
    tx.outputs[0].amount = 49;
    spend(WITHDRAW).tx(tx).rejects();
}

#[test]
fn withdraw_output_asset_wrong_rejects() {
    let mut tx = withdraw_tx();
    tx.outputs[0].asset = COLLATERAL;
    spend(WITHDRAW).tx(tx).rejects();
}

#[test]
fn withdraw_input0_not_settlement_rejects() {
    let tx = Tx {
        inputs: vec![input(COLLATERAL, 50, S)],
        outputs: vec![output(COLLATERAL, 50, R)],
        ..Default::default()
    };
    spend(WITHDRAW).tx(tx).rejects();
}

#[test]
fn withdraw_missing_output_rejects() {
    let mut tx = withdraw_tx();
    tx.outputs.clear();
    spend(WITHDRAW).tx(tx).rejects();
}

// ---------- expiry reclaim ----------

#[test]
fn reclaim_accepts_at_expiry() {
    spend(RECLAIM).tx(reclaim_tx()).accepts();
}

#[test]
fn reclaim_accepts_after_expiry_and_at_index_1() {
    spend(RECLAIM).tx(Tx { locktime: EXPIRY + 1, ..reclaim_tx() }).accepts();
    spend(RECLAIM).tx(Tx { index: 1, ..reclaim_tx() }).accepts();
}

#[test]
fn reclaim_before_expiry_rejects() {
    spend(RECLAIM).tx(Tx { locktime: EXPIRY - 1, ..reclaim_tx() }).rejects();
}

#[test]
fn reclaim_final_sequences_reject() {
    // Final sequences disable the effective lock time, so the lower bound is zero.
    let mut tx = reclaim_tx();
    for i in tx.inputs.iter_mut() {
        i.sequence = 0xffff_ffff;
    }
    spend(RECLAIM).tx(tx).rejects();
}

#[test]
fn reclaim_wrong_signature_rejects() {
    spend(RECLAIM).tx(reclaim_tx()).witness("USER_SIGHASH_ALL", "@SIG2").rejects();
}

#[test]
fn reclaim_invalid_signature_rejects() {
    spend(RECLAIM).tx(reclaim_tx()).witness("USER_SIGHASH_ALL", "@INVALID").rejects();
}

#[test]
fn reclaim_index_2_rejects() {
    let mut tx = reclaim_tx();
    tx.inputs.push(input(OTHER, 1, S));
    spend(RECLAIM).tx(Tx { index: 2, ..tx }).rejects();
}

#[test]
fn reclaim_input1_script_differs_rejects() {
    let mut tx = reclaim_tx();
    tx.inputs[1].script = R.to_vec();
    spend(RECLAIM).tx(tx).rejects();
}

#[test]
fn reclaim_input0_wrong_asset_rejects() {
    let mut tx = reclaim_tx();
    tx.inputs[0].asset = OTHER;
    spend(RECLAIM).tx(tx).rejects();
}

#[test]
fn reclaim_output0_wrong_amount_rejects() {
    let mut tx = reclaim_tx();
    tx.outputs[0].amount = 9;
    spend(RECLAIM).tx(tx).rejects();
}

#[test]
fn reclaim_output1_wrong_asset_rejects() {
    let mut tx = reclaim_tx();
    tx.outputs[1].asset = COLLATERAL;
    spend(RECLAIM).tx(tx).rejects();
}

#[test]
fn reclaim_missing_output_rejects() {
    let mut tx = reclaim_tx();
    tx.outputs.pop();
    spend(RECLAIM).tx(tx).rejects();
}
