//! Acceptance/rejection execution tests for the three-branch offer covenant.
//!
//! Default deployment: COLLATERAL_PER_CONTRACT = 10, PREMIUM_PER_COLLATERAL = 3,
//! EXPIRY_TIME = 1_700_000_000, USER_KEY = @PK1 (fixture key 1).
//! Asset tags: COLL=0x11.., PREM=0x22.., SETT=0x33..; other assets use 0x44/0x55.
//! Script tags: A=0xa0, B=0xb0, D=0xd0 (unconstrained).

mod common;
use common::{evaluate, inp, out, Input, Pairs, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

const A: u8 = 0xa0;
const B: u8 = 0xb0;
const D: u8 = 0xd0;
const COLL: u8 = 0x11;
const PREM: u8 = 0x22;
const SETT: u8 = 0x33;
const OTHER: u8 = 0x44;
const OTHER2: u8 = 0x55;
const EXPIRY: u32 = 1_700_000_000;

fn asset(tag: u8) -> String {
    format!("0x{}", hex::encode([tag; 32]))
}

fn params(per_contract: u64, rate: u64, expiry: u32) -> Pairs {
    vec![
        ("COLLATERAL_ASSET", asset(COLL)),
        ("PREMIUM_ASSET", asset(PREM)),
        ("SETTLEMENT_ASSET", asset(SETT)),
        ("COLLATERAL_PER_CONTRACT", per_contract.to_string()),
        ("PREMIUM_PER_COLLATERAL", rate.to_string()),
        ("EXPIRY_TIME", expiry.to_string()),
        ("USER_KEY", "@PK1".to_string()),
    ]
}

fn default_params() -> Pairs {
    params(10, 3, EXPIRY)
}

fn swap_wit(c: u64, change: bool, user_sig: &str) -> Pairs {
    vec![
        ("CHOICE", format!("Left(({c}, {change}))")),
        ("USER_SIG", user_sig.to_string()),
    ]
}

fn withdraw_wit(user_sig: &str) -> Pairs {
    vec![
        ("CHOICE", "Right(Left(()))".to_string()),
        ("USER_SIG", user_sig.to_string()),
    ]
}

fn reclaim_wit(user_sig: &str) -> Pairs {
    vec![
        ("CHOICE", "Right(Right(()))".to_string()),
        ("USER_SIG", user_sig.to_string()),
    ]
}

/// Asserts the predicate executes to completion.
fn expect_ok(name: &str, args: &Pairs, wit: &Pairs, tx: &Tx) {
    if let Err(f) = evaluate(SOURCE, args, wit, tx) {
        panic!("{name}: expected acceptance, got {f:?}");
    }
}

/// Asserts the predicate rejects during execution (not compilation or witness parsing).
fn expect_reject(name: &str, args: &Pairs, wit: &Pairs, tx: &Tx) {
    match evaluate(SOURCE, args, wit, tx) {
        Ok(()) => panic!("{name}: expected rejection, but the spend was accepted"),
        Err(f) => assert_eq!(f.stage, "execution", "{name}: rejected before execution: {f:?}"),
    }
}

// ---------------- swap: acceptance ----------------

#[test]
fn swap_without_change_accepts_and_needs_no_signature() {
    // c=100 -> p=300 matches both reserves. Input asset IDs are unconstrained.
    let tx = Tx::new(
        vec![inp(A, OTHER, 100), inp(A, OTHER2, 300)],
        vec![out(A, SETT, 1000), out(D, COLL, 100), out(D, PREM, 300)],
    );
    expect_ok("swap no-change", &default_params(), &swap_wit(100, false, "@INVALID"), &tx);
}

#[test]
fn swap_with_change_accepts() {
    let tx = Tx::new(
        vec![inp(A, COLL, 100), inp(A, PREM, 300)],
        vec![
            out(A, COLL, 60),
            out(A, PREM, 180),
            out(A, SETT, 400),
            out(D, COLL, 40),
            out(D, PREM, 120),
        ],
    );
    expect_ok("swap change", &default_params(), &swap_wit(40, true, "@INVALID"), &tx);
}

#[test]
fn swap_with_change_on_index_one_accepts() {
    let mut tx = Tx::new(
        vec![inp(A, COLL, 100), inp(A, PREM, 300)],
        vec![
            out(A, COLL, 60),
            out(A, PREM, 180),
            out(A, SETT, 400),
            out(D, COLL, 40),
            out(D, PREM, 120),
        ],
    );
    tx.index = 1;
    expect_ok("swap change index 1", &default_params(), &swap_wit(40, true, "@INVALID"), &tx);
}

#[test]
fn swap_zero_multiplier_zero_exchange_accepts() {
    // K=0: p=0 and s=0 gives div_mod_64(0,0)=(0,0) = (c,0) with c=0.
    let tx = Tx::new(
        vec![inp(A, COLL, 100), inp(A, PREM, 300)],
        vec![
            out(A, COLL, 100),
            out(A, PREM, 300),
            out(A, SETT, 0),
            out(D, COLL, 0),
            out(D, PREM, 0),
        ],
    );
    expect_ok("zero multiplier", &params(0, 3, EXPIRY), &swap_wit(0, true, "@INVALID"), &tx);
}

#[test]
fn swap_after_expiry_is_not_time_restricted() {
    let mut tx = Tx::new(
        vec![inp(A, OTHER, 100), inp(A, OTHER2, 300)],
        vec![out(A, SETT, 1000), out(D, COLL, 100), out(D, PREM, 300)],
    );
    tx.locktime = EXPIRY + 1000;
    expect_ok("swap after expiry", &default_params(), &swap_wit(100, false, "@INVALID"), &tx);
}

#[test]
fn swap_premium_at_top_of_u64_accepts() {
    // rate = 2^63, c = 1 -> p = 2^63 fits in 64 bits.
    let rate = 1u64 << 63;
    let tx = Tx::new(
        vec![inp(A, OTHER, 1), inp(A, OTHER2, rate)],
        vec![out(A, SETT, 10), out(D, COLL, 1), out(D, PREM, rate)],
    );
    expect_ok("premium fits", &params(10, rate, EXPIRY), &swap_wit(1, false, "@INVALID"), &tx);
}

// ---------------- swap: rejection ----------------

#[test]
fn swap_settlement_not_multiple_of_rate_rejects() {
    let tx = Tx::new(
        vec![inp(A, OTHER, 100), inp(A, OTHER2, 300)],
        vec![out(A, SETT, 999), out(D, COLL, 100), out(D, PREM, 300)],
    );
    expect_reject("settlement not multiple", &default_params(), &swap_wit(100, false, "@INVALID"), &tx);
}

#[test]
fn swap_settlement_mismatch_rejects() {
    // s=1100 gives quotient 110, not c=100.
    let tx = Tx::new(
        vec![inp(A, OTHER, 100), inp(A, OTHER2, 300)],
        vec![out(A, SETT, 1100), out(D, COLL, 100), out(D, PREM, 300)],
    );
    expect_reject("settlement mismatch", &default_params(), &swap_wit(100, false, "@INVALID"), &tx);
}

#[test]
fn swap_no_change_short_exchange_rejects() {
    // c=99 with c_available=100: without change, c must equal c_available.
    let tx = Tx::new(
        vec![inp(A, OTHER, 100), inp(A, OTHER2, 300)],
        vec![out(A, SETT, 990), out(D, COLL, 99), out(D, PREM, 297)],
    );
    expect_reject("no-change short", &default_params(), &swap_wit(99, false, "@INVALID"), &tx);
}

#[test]
fn swap_no_change_premium_reserve_mismatch_rejects() {
    // c=100 -> p=300, but premium reserve is 299.
    let tx = Tx::new(
        vec![inp(A, OTHER, 100), inp(A, OTHER2, 299)],
        vec![out(A, SETT, 1000), out(D, COLL, 100), out(D, PREM, 300)],
    );
    expect_reject("no-change premium mismatch", &default_params(), &swap_wit(100, false, "@INVALID"), &tx);
}

#[test]
fn swap_change_overdraw_collateral_rejects() {
    // c=101 > c_available=100: collateral change borrows.
    let tx = Tx::new(
        vec![inp(A, OTHER, 100), inp(A, OTHER2, 400)],
        vec![
            out(A, COLL, 0),
            out(A, PREM, 97),
            out(A, SETT, 1010),
            out(D, COLL, 101),
            out(D, PREM, 303),
        ],
    );
    expect_reject("change overdraw", &default_params(), &swap_wit(101, true, "@INVALID"), &tx);
}

#[test]
fn swap_change_wrong_collateral_change_amount_rejects() {
    let tx = Tx::new(
        vec![inp(A, COLL, 100), inp(A, PREM, 300)],
        vec![
            out(A, COLL, 61),
            out(A, PREM, 180),
            out(A, SETT, 400),
            out(D, COLL, 40),
            out(D, PREM, 120),
        ],
    );
    expect_reject("wrong collateral change", &default_params(), &swap_wit(40, true, "@INVALID"), &tx);
}

#[test]
fn swap_change_wrong_collateral_change_script_rejects() {
    let tx = Tx::new(
        vec![inp(A, COLL, 100), inp(A, PREM, 300)],
        vec![
            out(B, COLL, 60),
            out(A, PREM, 180),
            out(A, SETT, 400),
            out(D, COLL, 40),
            out(D, PREM, 120),
        ],
    );
    expect_reject("collateral change script", &default_params(), &swap_wit(40, true, "@INVALID"), &tx);
}

#[test]
fn swap_change_wrong_premium_change_asset_rejects() {
    let tx = Tx::new(
        vec![inp(A, COLL, 100), inp(A, PREM, 300)],
        vec![
            out(A, COLL, 60),
            out(A, COLL, 180),
            out(A, SETT, 400),
            out(D, COLL, 40),
            out(D, PREM, 120),
        ],
    );
    expect_reject("premium change asset", &default_params(), &swap_wit(40, true, "@INVALID"), &tx);
}

#[test]
fn swap_change_settlement_script_mismatch_rejects() {
    let tx = Tx::new(
        vec![inp(A, COLL, 100), inp(A, PREM, 300)],
        vec![
            out(A, COLL, 60),
            out(A, PREM, 180),
            out(B, SETT, 400),
            out(D, COLL, 40),
            out(D, PREM, 120),
        ],
    );
    expect_reject("settlement script", &default_params(), &swap_wit(40, true, "@INVALID"), &tx);
}

#[test]
fn swap_change_collateral_recipient_wrong_asset_rejects() {
    let tx = Tx::new(
        vec![inp(A, COLL, 100), inp(A, PREM, 300)],
        vec![
            out(A, COLL, 60),
            out(A, PREM, 180),
            out(A, SETT, 400),
            out(D, PREM, 40),
            out(D, PREM, 120),
        ],
    );
    expect_reject("collateral recipient asset", &default_params(), &swap_wit(40, true, "@INVALID"), &tx);
}

#[test]
fn swap_change_premium_recipient_wrong_amount_rejects() {
    let tx = Tx::new(
        vec![inp(A, COLL, 100), inp(A, PREM, 300)],
        vec![
            out(A, COLL, 60),
            out(A, PREM, 180),
            out(A, SETT, 400),
            out(D, COLL, 40),
            out(D, PREM, 119),
        ],
    );
    expect_reject("premium recipient amount", &default_params(), &swap_wit(40, true, "@INVALID"), &tx);
}

#[test]
fn swap_premium_product_overflow_rejects() {
    // c=2, rate=2^63 -> 128-bit product 2^64 has a nonzero high limb.
    // Reserve is 0, so only a wrapped low limb of 0 could pass; it must reject.
    let rate = 1u64 << 63;
    let tx = Tx::new(
        vec![inp(A, OTHER, 2), inp(A, OTHER2, 0)],
        vec![out(A, SETT, 20), out(D, COLL, 2), out(D, PREM, 0)],
    );
    expect_reject("premium overflow", &params(10, rate, EXPIRY), &swap_wit(2, false, "@INVALID"), &tx);
}

#[test]
fn swap_zero_multiplier_nonzero_exchange_rejects() {
    // K=0 forces s=0, which gives quotient 0 != c=1.
    let tx = Tx::new(
        vec![inp(A, COLL, 100), inp(A, PREM, 300)],
        vec![
            out(A, COLL, 99),
            out(A, PREM, 297),
            out(A, SETT, 0),
            out(D, COLL, 1),
            out(D, PREM, 3),
        ],
    );
    expect_reject("zero multiplier nonzero c", &params(0, 3, EXPIRY), &swap_wit(1, true, "@INVALID"), &tx);
}

#[test]
fn swap_zero_multiplier_nonzero_settlement_rejects() {
    // K=0, c=0: the native jet returns (0,5), so remainder 5 is nonzero.
    let tx = Tx::new(
        vec![inp(A, COLL, 100), inp(A, PREM, 300)],
        vec![
            out(A, COLL, 100),
            out(A, PREM, 300),
            out(A, SETT, 5),
            out(D, COLL, 0),
            out(D, PREM, 0),
        ],
    );
    expect_reject("zero multiplier nonzero s", &params(0, 3, EXPIRY), &swap_wit(0, true, "@INVALID"), &tx);
}

#[test]
fn swap_index_two_rejects() {
    let mut tx = Tx::new(
        vec![inp(A, OTHER, 100), inp(A, OTHER2, 300), inp(A, OTHER, 1)],
        vec![out(A, SETT, 1000), out(D, COLL, 100), out(D, PREM, 300)],
    );
    tx.index = 2;
    expect_reject("swap index 2", &default_params(), &swap_wit(100, false, "@INVALID"), &tx);
}

#[test]
fn swap_reserve_scripts_differ_rejects() {
    let tx = Tx::new(
        vec![inp(A, OTHER, 100), inp(B, OTHER2, 300)],
        vec![out(A, SETT, 1000), out(D, COLL, 100), out(D, PREM, 300)],
    );
    expect_reject("reserve scripts differ", &default_params(), &swap_wit(100, false, "@INVALID"), &tx);
}

#[test]
fn swap_no_change_missing_settlement_output_rejects() {
    let tx = Tx::new(
        vec![inp(A, OTHER, 100), inp(A, OTHER2, 300)],
        vec![out(D, COLL, 100), out(D, PREM, 300)],
    );
    expect_reject("missing settlement output", &default_params(), &swap_wit(100, false, "@INVALID"), &tx);
}

#[test]
fn swap_change_missing_premium_recipient_rejects() {
    let tx = Tx::new(
        vec![inp(A, COLL, 100), inp(A, PREM, 300)],
        vec![
            out(A, COLL, 60),
            out(A, PREM, 180),
            out(A, SETT, 400),
            out(D, COLL, 40),
        ],
    );
    expect_reject("missing premium recipient", &default_params(), &swap_wit(40, true, "@INVALID"), &tx);
}

// ---------------- settlement withdrawal ----------------

fn withdraw_tx(inputs: Vec<Input>, outputs: Vec<common::Output>) -> Tx {
    Tx::new(inputs, outputs)
}

#[test]
fn withdraw_accepts_with_user_signature() {
    let tx = withdraw_tx(vec![inp(A, SETT, 1000)], vec![out(D, SETT, 1000)]);
    expect_ok("withdraw", &default_params(), &withdraw_wit("@SIG1"), &tx);
}

#[test]
fn withdraw_accepts_with_other_settlement_utxos_present() {
    // No requirement to consume every other settlement UTXO.
    let tx = withdraw_tx(
        vec![inp(A, SETT, 1000), inp(B, SETT, 500)],
        vec![out(D, SETT, 1000)],
    );
    expect_ok("withdraw with other utxos", &default_params(), &withdraw_wit("@SIG1"), &tx);
}

#[test]
fn withdraw_invalid_signature_rejects() {
    let tx = withdraw_tx(vec![inp(A, SETT, 1000)], vec![out(D, SETT, 1000)]);
    expect_reject("withdraw invalid sig", &default_params(), &withdraw_wit("@INVALID"), &tx);
}

#[test]
fn withdraw_wrong_key_signature_rejects() {
    let tx = withdraw_tx(vec![inp(A, SETT, 1000)], vec![out(D, SETT, 1000)]);
    expect_reject("withdraw wrong key", &default_params(), &withdraw_wit("@SIG2"), &tx);
}

#[test]
fn withdraw_output_amount_mismatch_rejects() {
    let tx = withdraw_tx(vec![inp(A, SETT, 1000)], vec![out(D, SETT, 999)]);
    expect_reject("withdraw amount", &default_params(), &withdraw_wit("@SIG1"), &tx);
}

#[test]
fn withdraw_output_wrong_asset_rejects() {
    let tx = withdraw_tx(vec![inp(A, SETT, 1000)], vec![out(D, COLL, 1000)]);
    expect_reject("withdraw asset", &default_params(), &withdraw_wit("@SIG1"), &tx);
}

#[test]
fn withdraw_input_not_settlement_rejects() {
    let tx = withdraw_tx(vec![inp(A, COLL, 1000)], vec![out(D, SETT, 1000)]);
    expect_reject("withdraw input asset", &default_params(), &withdraw_wit("@SIG1"), &tx);
}

#[test]
fn withdraw_on_index_one_rejects() {
    let mut tx = withdraw_tx(
        vec![inp(A, SETT, 1000), inp(A, SETT, 5)],
        vec![out(D, SETT, 1000)],
    );
    tx.index = 1;
    expect_reject("withdraw index 1", &default_params(), &withdraw_wit("@SIG1"), &tx);
}

#[test]
fn withdraw_tampered_after_signing_rejects() {
    let mut tx = withdraw_tx(vec![inp(A, SETT, 1000)], vec![out(D, SETT, 1000)]);
    tx.mutate_output_after_signing = true;
    expect_reject("withdraw tampered", &default_params(), &withdraw_wit("@SIG1"), &tx);
}

// ---------------- expiry reclaim ----------------

fn reclaim_tx(inputs: Vec<Input>, outputs: Vec<common::Output>, locktime: u32) -> Tx {
    let mut tx = Tx::new(inputs, outputs);
    tx.locktime = locktime;
    tx
}

#[test]
fn reclaim_at_expiry_accepts() {
    let tx = reclaim_tx(
        vec![inp(A, COLL, 100), inp(A, PREM, 300)],
        vec![out(D, COLL, 100), out(D, PREM, 300)],
        EXPIRY,
    );
    expect_ok("reclaim at expiry", &default_params(), &reclaim_wit("@SIG1"), &tx);
}

#[test]
fn reclaim_one_second_before_expiry_rejects() {
    let tx = reclaim_tx(
        vec![inp(A, COLL, 100), inp(A, PREM, 300)],
        vec![out(D, COLL, 100), out(D, PREM, 300)],
        EXPIRY - 1,
    );
    expect_reject("reclaim before expiry", &default_params(), &reclaim_wit("@SIG1"), &tx);
}

#[test]
fn reclaim_final_sequence_disables_lock_rejects() {
    let mut inputs = vec![inp(A, COLL, 100), inp(A, PREM, 300)];
    inputs[0].sequence = 0xffff_ffff;
    inputs[1].sequence = 0xffff_ffff;
    let tx = reclaim_tx(inputs, vec![out(D, COLL, 100), out(D, PREM, 300)], EXPIRY);
    expect_reject("reclaim final sequence", &default_params(), &reclaim_wit("@SIG1"), &tx);
}

#[test]
fn reclaim_on_index_one_accepts() {
    let mut tx = reclaim_tx(
        vec![inp(A, COLL, 100), inp(A, PREM, 300)],
        vec![out(D, COLL, 100), out(D, PREM, 300)],
        EXPIRY,
    );
    tx.index = 1;
    expect_ok("reclaim index 1", &default_params(), &reclaim_wit("@SIG1"), &tx);
}

#[test]
fn reclaim_index_two_rejects() {
    let mut tx = reclaim_tx(
        vec![inp(A, COLL, 100), inp(A, PREM, 300), inp(A, OTHER, 1)],
        vec![out(D, COLL, 100), out(D, PREM, 300)],
        EXPIRY,
    );
    tx.index = 2;
    expect_reject("reclaim index 2", &default_params(), &reclaim_wit("@SIG1"), &tx);
}

#[test]
fn reclaim_reserve_scripts_differ_rejects() {
    let tx = reclaim_tx(
        vec![inp(A, COLL, 100), inp(B, PREM, 300)],
        vec![out(D, COLL, 100), out(D, PREM, 300)],
        EXPIRY,
    );
    expect_reject("reclaim scripts differ", &default_params(), &reclaim_wit("@SIG1"), &tx);
}

#[test]
fn reclaim_input_asset_mismatch_rejects() {
    let tx = reclaim_tx(
        vec![inp(A, COLL, 100), inp(A, SETT, 300)],
        vec![out(D, COLL, 100), out(D, PREM, 300)],
        EXPIRY,
    );
    expect_reject("reclaim premium input asset", &default_params(), &reclaim_wit("@SIG1"), &tx);
}

#[test]
fn reclaim_output_amount_mismatch_rejects() {
    let tx = reclaim_tx(
        vec![inp(A, COLL, 100), inp(A, PREM, 300)],
        vec![out(D, COLL, 100), out(D, PREM, 299)],
        EXPIRY,
    );
    expect_reject("reclaim output amount", &default_params(), &reclaim_wit("@SIG1"), &tx);
}

#[test]
fn reclaim_output_wrong_asset_rejects() {
    let tx = reclaim_tx(
        vec![inp(A, COLL, 100), inp(A, PREM, 300)],
        vec![out(D, COLL, 100), out(D, COLL, 300)],
        EXPIRY,
    );
    expect_reject("reclaim output asset", &default_params(), &reclaim_wit("@SIG1"), &tx);
}

#[test]
fn reclaim_output_scripts_are_unconstrained() {
    let tx = reclaim_tx(
        vec![inp(A, COLL, 100), inp(A, PREM, 300)],
        vec![out(B, COLL, 100), out(D, PREM, 300)],
        EXPIRY,
    );
    expect_ok("reclaim any output script", &default_params(), &reclaim_wit("@SIG1"), &tx);
}

#[test]
fn reclaim_invalid_signature_rejects() {
    let tx = reclaim_tx(
        vec![inp(A, COLL, 100), inp(A, PREM, 300)],
        vec![out(D, COLL, 100), out(D, PREM, 300)],
        EXPIRY,
    );
    expect_reject("reclaim invalid sig", &default_params(), &reclaim_wit("@INVALID"), &tx);
}

#[test]
fn reclaim_tampered_after_signing_rejects() {
    let mut tx = reclaim_tx(
        vec![inp(A, COLL, 100), inp(A, PREM, 300)],
        vec![out(D, COLL, 100), out(D, PREM, 300)],
        EXPIRY,
    );
    tx.mutate_output_after_signing = true;
    expect_reject("reclaim tampered", &default_params(), &reclaim_wit("@SIG1"), &tx);
}
