//! Acceptance/rejection execution tests for simf/contract.simf.
//! Each case runs the compiled program against a concrete transaction in the offline
//! Elements environment with real BIP340 signatures over the transaction's sig_all_hash.
mod common;
use common::{evaluate, kv, Failure, Input, Kv, Output, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Asset tags: configured collateral, premium and settlement assets, plus an unrelated asset.
const COLL: u8 = 0x11;
const PREM: u8 = 0x22;
const SETT: u8 = 0x33;
const OTHER: u8 = 0x44;

// Two distinct scriptPubKeys (only their SHA256 hashes matter to the program).
const SCRIPT_A: &[u8] = &[0x51, 0xa1, 0xa2];
const SCRIPT_B: &[u8] = &[0x52, 0xb1, 0xb2];

const EXPIRY: u32 = 1_700_000_000;
const COLL_PER: u64 = 10; // settlement per collateral
const PREM_PER: u64 = 3; // premium per collateral

const LOCK_ON: u32 = 0xfffffffe; // non-final: absolute locktime is enforced

fn asset(tag: u8) -> String {
    format!("0x{}", format!("{:02x}", tag).repeat(32))
}

fn params(coll_per: u64, prem_per: u64) -> Vec<Kv> {
    vec![
        kv("COLLATERAL_ASSET", asset(COLL)),
        kv("PREMIUM_ASSET", asset(PREM)),
        kv("SETTLEMENT_ASSET", asset(SETT)),
        kv("COLLATERAL_PER_CONTRACT", coll_per),
        kv("PREMIUM_PER_COLLATERAL", prem_per),
        kv("EXPIRY_TIME", EXPIRY),
        kv("USER_PUBLIC_KEY", "@PK1"),
    ]
}

fn standard_params() -> Vec<Kv> {
    params(COLL_PER, PREM_PER)
}

fn witness(selector: &str, sig: &str) -> Vec<Kv> {
    vec![kv("SELECTOR", selector), kv("USER_SIG", sig)]
}

fn input(script: &[u8], tag: u8, amount: u64) -> Input {
    Input {
        script: script.to_vec(),
        asset: [tag; 32],
        amount,
        sequence: LOCK_ON,
    }
}

fn output(script: &[u8], tag: u8, amount: u64) -> Output {
    Output {
        script: script.to_vec(),
        asset: [tag; 32],
        amount,
    }
}

fn swap_selector(c: u64, change: bool) -> String {
    format!("Left(({c}, {change}))")
}

const WITHDRAW: &str = "Right(Left(()))";
const RECLAIM: &str = "Right(Right(()))";

/// Reserves: input 0 collateral (script A, amount `c_avail`), input 1 premium (script A, `p_avail`).
fn reserves(c_avail: u64, p_avail: u64) -> Vec<Input> {
    vec![input(SCRIPT_A, COLL, c_avail), input(SCRIPT_A, PREM, p_avail)]
}

/// Swap with change, honest outputs for exchange `c` (c_avail=100, p_avail=300 baseline).
/// Output layout: 0 collateral change, 1 premium change, 2 settlement, 3 collateral, 4 premium.
fn honest_change_outputs(c: u64, c_avail: u64, p_avail: u64, p: u64) -> Vec<Output> {
    vec![
        output(SCRIPT_A, COLL, c_avail - c),
        output(SCRIPT_A, PREM, p_avail - p),
        output(SCRIPT_A, SETT, c * COLL_PER),
        output(SCRIPT_B, COLL, c),
        output(SCRIPT_B, PREM, p),
    ]
}

/// Swap without change: 0 settlement, 1 collateral recipient, 2 premium recipient.
fn honest_plain_outputs(c: u64, p: u64) -> Vec<Output> {
    vec![
        output(SCRIPT_A, SETT, c * COLL_PER),
        output(SCRIPT_B, COLL, c),
        output(SCRIPT_B, PREM, p),
    ]
}

fn run(args: &[Kv], wit: &[Kv], tx: &Tx) -> Result<(), Failure> {
    evaluate(SOURCE, args, wit, tx)
}

fn accept(args: &[Kv], wit: &[Kv], tx: &Tx) {
    if let Err(e) = run(args, wit, tx) {
        panic!("expected acceptance, got {} failure: {}", e.stage, e.message);
    }
}

fn reject(args: &[Kv], wit: &[Kv], tx: &Tx) {
    match run(args, wit, tx) {
        Ok(()) => panic!("expected rejection, but the program accepted"),
        Err(e) => assert_eq!(e.stage, "execution", "unexpected failure stage: {e:?}"),
    }
}

// ---------- swap, change variant ----------

#[test]
fn swap_with_change_accepts_honest_outputs() {
    let c = 10;
    let p = c * PREM_PER;
    let tx = Tx::new(reserves(100, 300), honest_change_outputs(c, 100, 300, p));
    accept(&standard_params(), &witness(&swap_selector(c, true), "@INVALID"), &tx);
}

#[test]
fn swap_ignores_user_signature_and_time() {
    // Swap needs no signature (an invalid witness is ignored) and no time limit,
    // so it also works after the expiry time.
    let c = 10;
    let p = c * PREM_PER;
    let mut tx = Tx::new(reserves(100, 300), honest_change_outputs(c, 100, 300, p));
    tx.locktime = EXPIRY + 1;
    accept(&standard_params(), &witness(&swap_selector(c, true), "@INVALID"), &tx);
}

#[test]
fn swap_accepts_reserve_at_index_one() {
    let c = 10;
    let p = c * PREM_PER;
    let mut tx = Tx::new(reserves(100, 300), honest_change_outputs(c, 100, 300, p));
    tx.current_index = 1;
    accept(&standard_params(), &witness(&swap_selector(c, true), "@INVALID"), &tx);
}

#[test]
fn swap_does_not_compare_input_asset_ids() {
    // Input 0 is labelled with an unrelated asset; the program reads only its amount.
    let c = 10;
    let p = c * PREM_PER;
    let inputs = vec![input(SCRIPT_A, OTHER, 100), input(SCRIPT_A, OTHER, 300)];
    let tx = Tx::new(inputs, honest_change_outputs(c, 100, 300, p));
    accept(&standard_params(), &witness(&swap_selector(c, true), "@INVALID"), &tx);
}

#[test]
fn swap_change_rejects_wrong_collateral_change_amount() {
    let c = 10;
    let p = c * PREM_PER;
    let mut outs = honest_change_outputs(c, 100, 300, p);
    outs[0].amount -= 1;
    let tx = Tx::new(reserves(100, 300), outs);
    reject(&standard_params(), &witness(&swap_selector(c, true), "@INVALID"), &tx);
}

#[test]
fn swap_change_rejects_wrong_premium_change_amount() {
    let c = 10;
    let p = c * PREM_PER;
    let mut outs = honest_change_outputs(c, 100, 300, p);
    outs[1].amount += 1;
    let tx = Tx::new(reserves(100, 300), outs);
    reject(&standard_params(), &witness(&swap_selector(c, true), "@INVALID"), &tx);
}

#[test]
fn swap_change_rejects_wrong_collateral_change_script() {
    let c = 10;
    let p = c * PREM_PER;
    let mut outs = honest_change_outputs(c, 100, 300, p);
    outs[0].script = SCRIPT_B.to_vec();
    let tx = Tx::new(reserves(100, 300), outs);
    reject(&standard_params(), &witness(&swap_selector(c, true), "@INVALID"), &tx);
}

#[test]
fn swap_change_rejects_wrong_premium_change_asset() {
    let c = 10;
    let p = c * PREM_PER;
    let mut outs = honest_change_outputs(c, 100, 300, p);
    outs[1].asset = [OTHER; 32];
    let tx = Tx::new(reserves(100, 300), outs);
    reject(&standard_params(), &witness(&swap_selector(c, true), "@INVALID"), &tx);
}

#[test]
fn swap_rejects_when_input_scripts_differ() {
    let c = 10;
    let p = c * PREM_PER;
    let inputs = vec![input(SCRIPT_A, COLL, 100), input(SCRIPT_B, PREM, 300)];
    let tx = Tx::new(inputs, honest_change_outputs(c, 100, 300, p));
    reject(&standard_params(), &witness(&swap_selector(c, true), "@INVALID"), &tx);
}

#[test]
fn swap_rejects_missing_second_reserve_input() {
    let c = 10;
    let p = c * PREM_PER;
    let tx = Tx::new(vec![input(SCRIPT_A, COLL, 100)], honest_change_outputs(c, 100, 300, p));
    reject(&standard_params(), &witness(&swap_selector(c, true), "@INVALID"), &tx);
}

#[test]
fn swap_rejects_current_index_two() {
    let c = 10;
    let p = c * PREM_PER;
    let mut tx = Tx::new(
        vec![input(SCRIPT_A, COLL, 100), input(SCRIPT_A, PREM, 300), input(SCRIPT_A, OTHER, 1)],
        honest_change_outputs(c, 100, 300, p),
    );
    tx.current_index = 2;
    reject(&standard_params(), &witness(&swap_selector(c, true), "@INVALID"), &tx);
}

#[test]
fn swap_rejects_settlement_remainder() {
    // s = 105 gives div_mod_64(105, 10) = (10, 5): remainder must be zero.
    let c = 10;
    let p = c * PREM_PER;
    let mut outs = honest_change_outputs(c, 100, 300, p);
    outs[2].amount = 105;
    let tx = Tx::new(reserves(100, 300), outs);
    reject(&standard_params(), &witness(&swap_selector(c, true), "@INVALID"), &tx);
}

#[test]
fn swap_rejects_settlement_quotient_mismatch() {
    // s = 90 gives quotient 9, not c = 10.
    let c = 10;
    let p = c * PREM_PER;
    let mut outs = honest_change_outputs(c, 100, 300, p);
    outs[2].amount = 90;
    let tx = Tx::new(reserves(100, 300), outs);
    reject(&standard_params(), &witness(&swap_selector(c, true), "@INVALID"), &tx);
}

#[test]
fn swap_rejects_wrong_settlement_script() {
    let c = 10;
    let p = c * PREM_PER;
    let mut outs = honest_change_outputs(c, 100, 300, p);
    outs[2].script = SCRIPT_B.to_vec();
    let tx = Tx::new(reserves(100, 300), outs);
    reject(&standard_params(), &witness(&swap_selector(c, true), "@INVALID"), &tx);
}

#[test]
fn swap_rejects_wrong_collateral_recipient_amount() {
    let c = 10;
    let p = c * PREM_PER;
    let mut outs = honest_change_outputs(c, 100, 300, p);
    outs[3].amount = c - 1;
    let tx = Tx::new(reserves(100, 300), outs);
    reject(&standard_params(), &witness(&swap_selector(c, true), "@INVALID"), &tx);
}

#[test]
fn swap_rejects_wrong_premium_recipient_amount() {
    let c = 10;
    let p = c * PREM_PER;
    let mut outs = honest_change_outputs(c, 100, 300, p);
    outs[4].amount = p - 1;
    // Keep the premium change consistent with the (wrong) recipient amount.
    outs[1].amount = 300 - (p - 1);
    let tx = Tx::new(reserves(100, 300), outs);
    reject(&standard_params(), &witness(&swap_selector(c, true), "@INVALID"), &tx);
}

#[test]
fn swap_rejects_exchange_exceeding_collateral_reserve() {
    // c = 101 > c_avail = 100: collateral change would borrow.
    // Outputs are written directly so no Rust-side subtraction underflows.
    let c = 101;
    let outs = vec![
        output(SCRIPT_A, COLL, 0),
        output(SCRIPT_A, PREM, 0),
        output(SCRIPT_A, SETT, c * COLL_PER),
        output(SCRIPT_B, COLL, c),
        output(SCRIPT_B, PREM, c * PREM_PER),
    ];
    let tx = Tx::new(reserves(100, 1000), outs);
    reject(&standard_params(), &witness(&swap_selector(c, true), "@INVALID"), &tx);
}

#[test]
fn swap_rejects_premium_exceeding_premium_reserve() {
    // p = 3 * 101 = 303 > p_avail = 300: premium change would borrow.
    // Outputs are written directly so no Rust-side subtraction underflows.
    let c = 101;
    let outs = vec![
        output(SCRIPT_A, COLL, 99),
        output(SCRIPT_A, PREM, 0),
        output(SCRIPT_A, SETT, c * COLL_PER),
        output(SCRIPT_B, COLL, c),
        output(SCRIPT_B, PREM, 303),
    ];
    let tx = Tx::new(reserves(200, 300), outs);
    reject(&standard_params(), &witness(&swap_selector(c, true), "@INVALID"), &tx);
}

// ---------- swap, no-change variant ----------

#[test]
fn swap_without_change_accepts_full_reserve_exchange() {
    let c = 100;
    let p = c * PREM_PER;
    let tx = Tx::new(reserves(100, 300), honest_plain_outputs(c, p));
    accept(&standard_params(), &witness(&swap_selector(c, false), "@INVALID"), &tx);
}

#[test]
fn swap_without_change_rejects_partial_exchange() {
    // c must equal c_available when there is no change output.
    let c = 99;
    let p = c * PREM_PER;
    let tx = Tx::new(reserves(100, 300), honest_plain_outputs(c, p));
    reject(&standard_params(), &witness(&swap_selector(c, false), "@INVALID"), &tx);
}

#[test]
fn swap_without_change_rejects_premium_not_equal_reserve() {
    // Premium reserve is 301 but the exchange implies p = 300 == p_avail is required.
    let c = 100;
    let p = c * PREM_PER;
    let tx = Tx::new(reserves(100, 301), honest_plain_outputs(c, p));
    reject(&standard_params(), &witness(&swap_selector(c, false), "@INVALID"), &tx);
}

#[test]
fn swap_without_change_rejects_wrong_premium_recipient() {
    let c = 100;
    let mut outs = honest_plain_outputs(c, 300);
    outs[2].amount = 299;
    let tx = Tx::new(reserves(100, 300), outs);
    reject(&standard_params(), &witness(&swap_selector(c, false), "@INVALID"), &tx);
}

#[test]
fn swap_without_change_rejects_wrong_settlement_units() {
    let c = 100;
    let mut outs = honest_plain_outputs(c, 300);
    outs[0].amount = 1000 + 1;
    let tx = Tx::new(reserves(100, 300), outs);
    reject(&standard_params(), &witness(&swap_selector(c, false), "@INVALID"), &tx);
}

#[test]
fn swap_without_change_rejects_missing_outputs() {
    let c = 100;
    let mut outs = honest_plain_outputs(c, 300);
    outs.truncate(2);
    let tx = Tx::new(reserves(100, 300), outs);
    reject(&standard_params(), &witness(&swap_selector(c, false), "@INVALID"), &tx);
}

// ---------- rate edge cases ----------

#[test]
fn premium_product_high_limb_rejects_wrapped_value() {
    // rate = 2^63, c = 2: the 128-bit product is 2^64, whose low limb is zero.
    // Output premium 0 must be rejected because the high limb is nonzero.
    // Reserves are chosen so c == c_avail and p == p_avail = 0 hold; the only failing
    // requirement is the high-limb check, so the rejection is for the intended reason.
    let rate: u64 = 1 << 63;
    let c = 2;
    let inputs = reserves(2, 0);
    let outs = vec![
        output(SCRIPT_A, SETT, c * COLL_PER),
        output(SCRIPT_B, COLL, c),
        output(SCRIPT_B, PREM, 0),
    ];
    let tx = Tx::new(inputs, outs);
    reject(&params(COLL_PER, rate), &witness(&swap_selector(c, false), "@INVALID"), &tx);
}

#[test]
fn zero_premium_rate_forces_zero_premium() {
    let c = 5;
    // p = c * 0 = 0 and the no-change branch needs p == p_available.
    let inputs = reserves(5, 0);
    let outs = vec![
        output(SCRIPT_A, SETT, c * COLL_PER),
        output(SCRIPT_B, COLL, c),
        output(SCRIPT_B, PREM, 0),
    ];
    let tx = Tx::new(inputs, outs);
    accept(&params(COLL_PER, 0), &witness(&swap_selector(c, false), "@INVALID"), &tx);

    let mut bad = tx.clone();
    bad.outputs[2].amount = 1;
    reject(&params(COLL_PER, 0), &witness(&swap_selector(c, false), "@INVALID"), &bad);
}

#[test]
fn zero_collateral_multiplier_requires_zero_settlement_and_exchange() {
    // With COLLATERAL_PER_CONTRACT = 0, div_mod_64(s, 0) = (0, s): only c = 0, s = 0 passes.
    let zero_tx = Tx::new(
        reserves(0, 0),
        vec![
            output(SCRIPT_A, SETT, 0),
            output(SCRIPT_B, COLL, 0),
            output(SCRIPT_B, PREM, 0),
        ],
    );
    accept(&params(0, PREM_PER), &witness(&swap_selector(0, false), "@INVALID"), &zero_tx);

    let nonzero_settlement = Tx::new(
        reserves(0, 0),
        vec![
            output(SCRIPT_A, SETT, 7),
            output(SCRIPT_B, COLL, 0),
            output(SCRIPT_B, PREM, 0),
        ],
    );
    reject(
        &params(0, PREM_PER),
        &witness(&swap_selector(0, false), "@INVALID"),
        &nonzero_settlement,
    );
}

// ---------- settlement withdrawal ----------

fn withdraw_tx(settlement_in: u64, settlement_out: u64) -> Tx {
    Tx::new(
        vec![input(SCRIPT_A, SETT, settlement_in)],
        vec![output(SCRIPT_B, SETT, settlement_out)],
    )
}

#[test]
fn withdrawal_accepts_user_signature_and_matching_amount() {
    accept(&standard_params(), &witness(WITHDRAW, "@SIG1"), &withdraw_tx(500, 500));
}

#[test]
fn withdrawal_accepts_before_expiry() {
    let mut tx = withdraw_tx(500, 500);
    tx.locktime = 0;
    accept(&standard_params(), &witness(WITHDRAW, "@SIG1"), &tx);
}

#[test]
fn withdrawal_accepts_extra_settlement_inputs_unconsumed() {
    // No requirement to consume other settlement UTXOs.
    let mut tx = withdraw_tx(500, 500);
    tx.inputs.push(input(SCRIPT_A, SETT, 42));
    accept(&standard_params(), &witness(WITHDRAW, "@SIG1"), &tx);
}

#[test]
fn withdrawal_rejects_missing_signature() {
    reject(&standard_params(), &witness(WITHDRAW, "@INVALID"), &withdraw_tx(500, 500));
}

#[test]
fn withdrawal_rejects_wrong_key_signature() {
    reject(&standard_params(), &witness(WITHDRAW, "@SIG2"), &withdraw_tx(500, 500));
}

#[test]
fn withdrawal_rejects_output_amount_mismatch() {
    reject(&standard_params(), &witness(WITHDRAW, "@SIG1"), &withdraw_tx(500, 499));
}

#[test]
fn withdrawal_rejects_wrong_input_asset() {
    let tx = Tx::new(
        vec![input(SCRIPT_A, COLL, 500)],
        vec![output(SCRIPT_B, SETT, 500)],
    );
    reject(&standard_params(), &witness(WITHDRAW, "@SIG1"), &tx);
}

#[test]
fn withdrawal_rejects_wrong_output_asset() {
    let tx = Tx::new(
        vec![input(SCRIPT_A, SETT, 500)],
        vec![output(SCRIPT_B, COLL, 500)],
    );
    reject(&standard_params(), &witness(WITHDRAW, "@SIG1"), &tx);
}

#[test]
fn withdrawal_rejects_current_index_one() {
    let mut tx = Tx::new(
        vec![input(SCRIPT_A, SETT, 500), input(SCRIPT_A, SETT, 500)],
        vec![output(SCRIPT_B, SETT, 500)],
    );
    tx.current_index = 1;
    reject(&standard_params(), &witness(WITHDRAW, "@SIG1"), &tx);
}

#[test]
fn withdrawal_signature_covers_outputs() {
    // Changing output 0's script after signing invalidates the full-transaction signature.
    let mut tx = withdraw_tx(500, 500);
    tx.mutate_output_script = Some(0);
    reject(&standard_params(), &witness(WITHDRAW, "@SIG1"), &tx);
}

// ---------- expiry reclaim ----------

fn reclaim_tx(c: u64, p: u64) -> Tx {
    let mut tx = Tx::new(
        reserves(c, p),
        vec![output(SCRIPT_B, COLL, c), output(SCRIPT_B, PREM, p)],
    );
    tx.locktime = EXPIRY;
    tx
}

#[test]
fn reclaim_accepts_at_expiry_with_signature() {
    accept(&standard_params(), &witness(RECLAIM, "@SIG1"), &reclaim_tx(100, 300));
}

#[test]
fn reclaim_accepts_after_expiry() {
    let mut tx = reclaim_tx(100, 300);
    tx.locktime = EXPIRY + 1000;
    accept(&standard_params(), &witness(RECLAIM, "@SIG1"), &tx);
}

#[test]
fn reclaim_accepts_reserve_at_index_one() {
    let mut tx = reclaim_tx(100, 300);
    tx.current_index = 1;
    accept(&standard_params(), &witness(RECLAIM, "@SIG1"), &tx);
}

#[test]
fn reclaim_rejects_one_below_expiry() {
    let mut tx = reclaim_tx(100, 300);
    tx.locktime = EXPIRY - 1;
    reject(&standard_params(), &witness(RECLAIM, "@SIG1"), &tx);
}

#[test]
fn reclaim_rejects_final_sequence_disabling_locktime() {
    let mut tx = reclaim_tx(100, 300);
    for i in tx.inputs.iter_mut() {
        i.sequence = 0xffffffff;
    }
    reject(&standard_params(), &witness(RECLAIM, "@SIG1"), &tx);
}

#[test]
fn reclaim_rejects_missing_or_wrong_signature() {
    reject(&standard_params(), &witness(RECLAIM, "@INVALID"), &reclaim_tx(100, 300));
    reject(&standard_params(), &witness(RECLAIM, "@SIG2"), &reclaim_tx(100, 300));
}

#[test]
fn reclaim_rejects_wrong_collateral_output_amount() {
    let mut tx = reclaim_tx(100, 300);
    tx.outputs[0].amount = 99;
    reject(&standard_params(), &witness(RECLAIM, "@SIG1"), &tx);
}

#[test]
fn reclaim_rejects_wrong_premium_output_amount() {
    let mut tx = reclaim_tx(100, 300);
    tx.outputs[1].amount = 301;
    reject(&standard_params(), &witness(RECLAIM, "@SIG1"), &tx);
}

#[test]
fn reclaim_rejects_input_scripts_differ() {
    let mut tx = reclaim_tx(100, 300);
    tx.inputs[1].script = SCRIPT_B.to_vec();
    reject(&standard_params(), &witness(RECLAIM, "@SIG1"), &tx);
}

#[test]
fn reclaim_rejects_wrong_reserve_asset() {
    let mut tx = reclaim_tx(100, 300);
    tx.inputs[0].asset = [PREM; 32];
    reject(&standard_params(), &witness(RECLAIM, "@SIG1"), &tx);
}

#[test]
fn reclaim_signature_covers_outputs() {
    let mut tx = reclaim_tx(100, 300);
    tx.mutate_output_script = Some(1);
    reject(&standard_params(), &witness(RECLAIM, "@SIG1"), &tx);
}
