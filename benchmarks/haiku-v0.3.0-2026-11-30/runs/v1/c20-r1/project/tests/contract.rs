mod common;
use common::{run, run_params, u, Failure, Tx, COLL, EXPIRY, M, P, PREM, SETTLE};

// Script tags: S is the shared covenant script; OTHER is a different script; ANY is a free destination.
const S: u8 = 1;
const OTHER: u8 = 2;
const ANY: u8 = 9;
const ANY_ASSET: [u8; 32] = [0x99; 32];

const SWAP_NO_CHANGE: &str = "Left((5, false))";
const SWAP_CHANGE: &str = "Left((5, true))";
const WITHDRAW: &str = "Right(Left(()))";
const RECLAIM: &str = "Right(Right(()))";
const USER_SIG: &str = "@SIG1";
const WRONG_KEY_SIG: &str = "@SIG2";
const BAD_SIG: &str = "@INVALID";

fn accepted(result: Result<(), Failure>) {
    if let Err(e) = result {
        panic!("expected acceptance, got {e:?}");
    }
}

fn rejected(result: Result<(), Failure>) {
    match result {
        Ok(()) => panic!("expected rejection, got acceptance"),
        Err(e) => assert_eq!(e.stage, "execution", "rejected at wrong stage: {e:?}"),
    }
}

/// Standard swap without change: reserves c_available=5, p_available=15 (c=5, p=15 at P=3).
fn swap_no_change_tx() -> Tx {
    Tx::new(
        vec![u(S, ANY_ASSET, 5), u(S, ANY_ASSET, 15)],
        vec![u(S, SETTLE, 50), u(ANY, COLL, 5), u(ANY, PREM, 15)],
    )
}

/// Swap with change: reserves 8 and 20; exchange c=5, p=15; leftover 3 and 5.
fn swap_change_tx() -> Tx {
    Tx::new(
        vec![u(S, ANY_ASSET, 8), u(S, ANY_ASSET, 20)],
        vec![
            u(S, COLL, 3),
            u(S, PREM, 5),
            u(S, SETTLE, 50),
            u(ANY, COLL, 5),
            u(ANY, PREM, 15),
        ],
    )
}

// ---------- Swap: acceptance ----------

#[test]
fn swap_without_change_accepts() {
    accepted(run(SWAP_NO_CHANGE, BAD_SIG, &swap_no_change_tx()));
}

#[test]
fn swap_with_change_accepts() {
    accepted(run(SWAP_CHANGE, BAD_SIG, &swap_change_tx()));
}

#[test]
fn swap_from_input_index_1_accepts() {
    let mut tx = swap_change_tx();
    tx.index = 1;
    accepted(run(SWAP_CHANGE, BAD_SIG, &tx));
}

#[test]
fn swap_after_expiry_needs_no_time_check() {
    let mut tx = swap_no_change_tx();
    tx.locktime = EXPIRY + 100_000;
    accepted(run(SWAP_NO_CHANGE, BAD_SIG, &tx));
}

#[test]
fn swap_ignores_input_asset_ids() {
    // Reserve inputs carry arbitrary assets; the covenant never compares them.
    accepted(run(SWAP_NO_CHANGE, BAD_SIG, &swap_no_change_tx()));
}

// ---------- Swap: rejection ----------

#[test]
fn swap_premium_below_product_rejected() {
    let mut tx = swap_no_change_tx();
    tx.inputs[1].amount = 14;
    tx.outputs[2].amount = 14;
    rejected(run(SWAP_NO_CHANGE, BAD_SIG, &tx));
}

#[test]
fn swap_premium_above_product_rejected() {
    let mut tx = swap_no_change_tx();
    tx.inputs[1].amount = 16;
    tx.outputs[2].amount = 16;
    rejected(run(SWAP_NO_CHANGE, BAD_SIG, &tx));
}

#[test]
fn swap_product_overflow_rejected() {
    // c = 2^63: 3 * 2^63 needs a high limb, so no 64-bit premium can match it.
    // The low limb (2^63) is the value a truncating check would accept, so use it as the premium.
    let c: u64 = 1 << 63;
    let p_low: u64 = 1 << 63;
    let tx = Tx::new(
        vec![u(S, ANY_ASSET, c), u(S, ANY_ASSET, p_low)],
        vec![u(S, SETTLE, 0), u(ANY, COLL, c), u(ANY, PREM, p_low)],
    );
    rejected(run(SWAP_NO_CHANGE, BAD_SIG, &tx));
}

#[test]
fn swap_no_change_requires_exact_reserves() {
    let mut tx = swap_no_change_tx();
    tx.inputs[0].amount = 6; // c_available must equal c
    rejected(run(SWAP_NO_CHANGE, BAD_SIG, &tx));
}

#[test]
fn swap_settlement_amount_not_multiple_rejected() {
    let mut tx = swap_no_change_tx();
    tx.outputs[0].amount = 49;
    rejected(run(SWAP_NO_CHANGE, BAD_SIG, &tx));
}

#[test]
fn swap_settlement_wrong_script_rejected() {
    let mut tx = swap_no_change_tx();
    tx.outputs[0].tag = OTHER;
    rejected(run(SWAP_NO_CHANGE, BAD_SIG, &tx));
}

#[test]
fn swap_settlement_wrong_asset_rejected() {
    let mut tx = swap_no_change_tx();
    tx.outputs[0].asset = COLL;
    rejected(run(SWAP_NO_CHANGE, BAD_SIG, &tx));
}

#[test]
fn swap_input1_script_differs_rejected() {
    let mut tx = swap_no_change_tx();
    tx.inputs[1].tag = OTHER;
    rejected(run(SWAP_NO_CHANGE, BAD_SIG, &tx));
}

#[test]
fn swap_missing_input1_rejected() {
    let tx = Tx::new(
        vec![u(S, ANY_ASSET, 5)],
        vec![u(S, SETTLE, 50), u(ANY, COLL, 5), u(ANY, PREM, 15)],
    );
    rejected(run(SWAP_NO_CHANGE, BAD_SIG, &tx));
}

#[test]
fn swap_index_2_rejected() {
    let mut tx = swap_no_change_tx();
    tx.inputs.push(u(S, ANY_ASSET, 1));
    tx.index = 2;
    rejected(run(SWAP_NO_CHANGE, BAD_SIG, &tx));
}

#[test]
fn swap_change_collateral_wrong_amount_rejected() {
    let mut tx = swap_change_tx();
    tx.outputs[0].amount = 2; // must be 8 - 5 = 3
    rejected(run(SWAP_CHANGE, BAD_SIG, &tx));
}

#[test]
fn swap_change_collateral_wrong_script_rejected() {
    let mut tx = swap_change_tx();
    tx.outputs[0].tag = OTHER;
    rejected(run(SWAP_CHANGE, BAD_SIG, &tx));
}

#[test]
fn swap_change_premium_wrong_script_rejected() {
    let mut tx = swap_change_tx();
    tx.outputs[1].tag = OTHER; // must equal input 1's script
    rejected(run(SWAP_CHANGE, BAD_SIG, &tx));
}

#[test]
fn swap_change_premium_borrow_rejected() {
    // p_available = 10 < p = 15: premium subtraction borrows.
    let mut tx = swap_change_tx();
    tx.inputs[1].amount = 10;
    tx.outputs[1].amount = 0;
    rejected(run(SWAP_CHANGE, BAD_SIG, &tx));
}

#[test]
fn swap_change_recipient_premium_wrong_rejected() {
    let mut tx = swap_change_tx();
    tx.outputs[4].amount = 14;
    rejected(run(SWAP_CHANGE, BAD_SIG, &tx));
}

// ---------- Zero multipliers (deployment edge cases) ----------

#[test]
fn zero_settlement_multiplier_accepts_only_zero_exchange() {
    // With M = 0, div_mod_64(0, 0) == (0, 0), so c = 0 and s = 0 is the only accepted swap.
    let tx = Tx::new(
        vec![u(S, ANY_ASSET, 0), u(S, ANY_ASSET, 0)],
        vec![u(S, SETTLE, 0), u(ANY, COLL, 0), u(ANY, PREM, 0)],
    );
    accepted(run_params(0, P, "Left((0, false))", BAD_SIG, &tx));
}

#[test]
fn zero_settlement_multiplier_rejects_nonzero_exchange() {
    let tx = Tx::new(
        vec![u(S, ANY_ASSET, 3), u(S, ANY_ASSET, 9)],
        vec![u(S, SETTLE, 0), u(ANY, COLL, 3), u(ANY, PREM, 9)],
    );
    rejected(run_params(0, P, "Left((3, false))", BAD_SIG, &tx));
}

#[test]
fn zero_premium_multiplier_requires_zero_premium() {
    // With P = 0 the 128-bit product is 0 for any c, so the premium recipient must carry 0.
    let accept = Tx::new(
        vec![u(S, ANY_ASSET, 5), u(S, ANY_ASSET, 0)],
        vec![u(S, SETTLE, 50), u(ANY, COLL, 5), u(ANY, PREM, 0)],
    );
    accepted(run_params(M, 0, SWAP_NO_CHANGE, BAD_SIG, &accept));
    let reject = Tx::new(
        vec![u(S, ANY_ASSET, 5), u(S, ANY_ASSET, 1)],
        vec![u(S, SETTLE, 50), u(ANY, COLL, 5), u(ANY, PREM, 1)],
    );
    rejected(run_params(M, 0, SWAP_NO_CHANGE, BAD_SIG, &reject));
}

// ---------- Settlement withdrawal ----------

fn withdraw_tx() -> Tx {
    Tx::new(vec![u(S, SETTLE, 50)], vec![u(ANY, SETTLE, 50)])
}

#[test]
fn withdraw_accepts_with_user_signature() {
    accepted(run(WITHDRAW, USER_SIG, &withdraw_tx()));
}

#[test]
fn withdraw_invalid_signature_rejected() {
    rejected(run(WITHDRAW, BAD_SIG, &withdraw_tx()));
}

#[test]
fn withdraw_wrong_key_signature_rejected() {
    rejected(run(WITHDRAW, WRONG_KEY_SIG, &withdraw_tx()));
}

#[test]
fn withdraw_amount_mismatch_rejected() {
    let mut tx = withdraw_tx();
    tx.outputs[0].amount = 49;
    rejected(run(WITHDRAW, USER_SIG, &tx));
}

#[test]
fn withdraw_must_be_input_0() {
    let mut tx = Tx::new(
        vec![u(ANY, ANY_ASSET, 1), u(S, SETTLE, 50)],
        vec![u(ANY, SETTLE, 50)],
    );
    tx.index = 1;
    rejected(run(WITHDRAW, USER_SIG, &tx));
}

#[test]
fn withdraw_non_settlement_input_rejected() {
    let mut tx = withdraw_tx();
    tx.inputs[0].asset = COLL;
    rejected(run(WITHDRAW, USER_SIG, &tx));
}

#[test]
fn withdraw_ignores_other_settlement_utxos() {
    // Other settlement UTXOs need not be consumed; the covenant only checks input 0 and output 0.
    let tx = Tx::new(
        vec![u(S, SETTLE, 50), u(OTHER, SETTLE, 30)],
        vec![u(ANY, SETTLE, 50)],
    );
    accepted(run(WITHDRAW, USER_SIG, &tx));
}

// ---------- Expiry reclaim ----------

fn reclaim_tx() -> Tx {
    let mut tx = Tx::new(
        vec![u(S, COLL, 10), u(S, PREM, 30)],
        vec![u(ANY, COLL, 10), u(ANY, PREM, 30)],
    );
    tx.locktime = EXPIRY;
    tx
}

#[test]
fn reclaim_at_expiry_accepts() {
    accepted(run(RECLAIM, USER_SIG, &reclaim_tx()));
}

#[test]
fn reclaim_before_expiry_rejected() {
    let mut tx = reclaim_tx();
    tx.locktime = EXPIRY - 1;
    rejected(run(RECLAIM, USER_SIG, &tx));
}

#[test]
fn reclaim_final_sequence_rejected() {
    // Final sequence disables the absolute lock time, so the effective lock is zero.
    let mut tx = reclaim_tx();
    tx.sequence = 0xffff_ffff;
    rejected(run(RECLAIM, USER_SIG, &tx));
}

#[test]
fn reclaim_invalid_signature_rejected() {
    rejected(run(RECLAIM, BAD_SIG, &reclaim_tx()));
}

#[test]
fn reclaim_input1_script_differs_rejected() {
    let mut tx = reclaim_tx();
    tx.inputs[1].tag = OTHER;
    rejected(run(RECLAIM, USER_SIG, &tx));
}

#[test]
fn reclaim_wrong_input_asset_rejected() {
    let mut tx = reclaim_tx();
    tx.inputs[1].asset = COLL;
    rejected(run(RECLAIM, USER_SIG, &tx));
}

#[test]
fn reclaim_output_short_rejected() {
    let mut tx = reclaim_tx();
    tx.outputs[0].amount = 9;
    rejected(run(RECLAIM, USER_SIG, &tx));
}

#[test]
fn reclaim_index_2_rejected() {
    let mut tx = reclaim_tx();
    tx.inputs.push(u(S, ANY_ASSET, 1));
    tx.index = 2;
    rejected(run(RECLAIM, USER_SIG, &tx));
}
