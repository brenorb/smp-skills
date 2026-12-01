//! Acceptance/rejection execution tests for the five-branch option covenant (simf/contract.simf).
mod common;
use common::{evaluate, Failure, Input, Output, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

const START: u32 = 1_700_000_000;
const EXPIRY: u32 = 1_800_000_000;
const COLL_PER: u64 = 100;
const SETT_PER: u64 = 50;

const COLL: [u8; 32] = [0x11; 32];
const SETT: [u8; 32] = [0x22; 32];
const OPT: [u8; 32] = [0x33; 32];
const GRA: [u8; 32] = [0x44; 32];
const OPT_TOK: [u8; 32] = [0x55; 32];
const GRA_TOK: [u8; 32] = [0x66; 32];
const OTHER_ASSET: [u8; 32] = [0x77; 32];

const COV: &[u8] = &[0x51, 0x52]; // covenant script (shared by all covenant positions)
const BURN: &[u8] = &[0x6a]; // OP_RETURN: a burn output
const OTHER: &[u8] = &[0x53]; // unrelated script

fn hex32(b: [u8; 32]) -> String {
    format!("0x{}", hex::encode(b))
}

fn zero() -> String {
    format!("0x{}", "00".repeat(32))
}

fn params() -> Vec<(&'static str, String)> {
    vec![
        ("START_TIME", START.to_string()),
        ("EXPIRY_TIME", EXPIRY.to_string()),
        ("COLLATERAL_ASSET_ID", hex32(COLL)),
        ("SETTLEMENT_ASSET_ID", hex32(SETT)),
        ("OPTION_ASSET_ID", hex32(OPT)),
        ("GRANTOR_ASSET_ID", hex32(GRA)),
        ("OPTION_REISSUANCE_TOKEN_ID", hex32(OPT_TOK)),
        ("GRANTOR_REISSUANCE_TOKEN_ID", hex32(GRA_TOK)),
        ("COLLATERAL_PER_CONTRACT", COLL_PER.to_string()),
        ("SETTLEMENT_PER_CONTRACT", SETT_PER.to_string()),
    ]
}

fn run(tx: &Tx, branch: String) -> Result<(), Failure> {
    evaluate(SOURCE, &params(), &[("BRANCH", branch)], tx)
}

fn accept(tx: &Tx, branch: String) {
    if let Err(e) = run(tx, branch) {
        panic!("expected acceptance, got {e:?}");
    }
}

fn reject(tx: &Tx, branch: String) {
    match run(tx, branch) {
        Ok(()) => panic!("expected rejection, but the program accepted"),
        Err(e) => assert_eq!(e.stage, "execution", "not a predicate rejection: {e:?}"),
    }
}

fn inp(script: &[u8], asset: [u8; 32], amount: u64) -> Input {
    Input {
        script: script.to_vec(),
        asset,
        amount,
        sequence: 0xffff_fffe,
        issuance: None,
    }
}

fn out(script: &[u8], asset: [u8; 32], amount: u64) -> Output {
    Output {
        script: script.to_vec(),
        asset,
        amount,
    }
}

fn tx(inputs: Vec<Input>, outputs: Vec<Output>) -> Tx {
    Tx {
        inputs,
        outputs,
        lock_time: 0,
        version: 2,
        index: 0,
    }
}

// ---------- branch witness encodings ----------
// Either<Either<Funding, Either<Exercise, Settlement>>, Either<Expiry, Cancellation>>

fn funding(settle: u64) -> String {
    let z = zero();
    format!("Left(Left(({settle}, {z}, {z}, {z}, {z}, {z}, {z}, {z}, {z})))")
}

fn exercise(change: bool, n: u64, collateral: u64, settlement: u64) -> String {
    format!("Left(Right(Left(({change}, {n}, {collateral}, {settlement}))))")
}

fn settlement(change: bool, n: u64, s: u64) -> String {
    format!("Left(Right(Right(({change}, {n}, {s}))))")
}

fn expiry(change: bool, n: u64, c: u64) -> String {
    format!("Right(Left(({change}, {n}, {c})))")
}

fn cancellation(change: bool, n: u64, c: u64) -> String {
    format!("Right(Right(({change}, {n}, {c})))")
}

// ---------- funding ----------

fn funding_tx(n: u64) -> Tx {
    let mut option_token = inp(COV, OPT_TOK, 1);
    option_token.issuance = Some(n);
    let mut grantor_token = inp(COV, GRA_TOK, 1);
    grantor_token.issuance = Some(n);
    tx(
        vec![option_token, grantor_token],
        vec![
            out(COV, OPT_TOK, 1),
            out(COV, GRA_TOK, 1),
            out(COV, COLL, COLL_PER * n),
            out(OTHER, OPT, n),
            out(OTHER, GRA, n),
        ],
    )
}

#[test]
fn funding_accepts_at_index0() {
    accept(&funding_tx(2), funding(100));
}

#[test]
fn funding_accepts_at_index1() {
    let mut t = funding_tx(2);
    t.index = 1;
    accept(&t, funding(100));
}

#[test]
fn funding_accepts_zero_quantity_without_positivity_check() {
    accept(&funding_tx(0), funding(0));
}

#[test]
fn funding_rejects_index2() {
    let mut t = funding_tx(2);
    t.index = 2;
    reject(&t, funding(100));
}

#[test]
fn funding_rejects_option_token_amount_not_one() {
    let mut t = funding_tx(2);
    t.inputs[0].amount = 2;
    reject(&t, funding(100));
}

#[test]
fn funding_rejects_missing_issuance_on_input0() {
    let mut t = funding_tx(2);
    t.inputs[0].issuance = None;
    reject(&t, funding(100));
}

#[test]
fn funding_rejects_grantor_issuance_mismatch() {
    let mut t = funding_tx(2);
    t.inputs[1].issuance = Some(3);
    reject(&t, funding(100));
}

#[test]
fn funding_rejects_collateral_not_exact_multiple() {
    let mut t = funding_tx(2);
    t.outputs[2].amount = 199;
    reject(&t, funding(100));
}

#[test]
fn funding_rejects_settlement_not_exact_multiple() {
    reject(&funding_tx(2), funding(101));
}

#[test]
fn funding_rejects_output_script_mismatch() {
    let mut t = funding_tx(2);
    t.outputs[1].script = OTHER.to_vec();
    reject(&t, funding(100));
}

#[test]
fn funding_rejects_wrong_option_asset_at_output3() {
    let mut t = funding_tx(2);
    t.outputs[3].asset = GRA;
    reject(&t, funding(100));
}

#[test]
fn funding_rejects_missing_grantor_output() {
    let mut t = funding_tx(2);
    t.outputs.truncate(4);
    reject(&t, funding(100));
}

// ---------- cancellation (collateral c, burn n option + n grantor) ----------

#[test]
fn cancel_change_accepts() {
    let t = tx(
        vec![inp(COV, COLL, 500)],
        vec![out(COV, COLL, 300), out(BURN, OPT, 2), out(BURN, GRA, 2)],
    );
    accept(&t, cancellation(true, 2, 200));
}

#[test]
fn cancel_zero_change_accepts() {
    let t = tx(
        vec![inp(COV, COLL, 200)],
        vec![out(COV, COLL, 0), out(BURN, OPT, 2), out(BURN, GRA, 2)],
    );
    accept(&t, cancellation(true, 2, 200));
}

#[test]
fn cancel_no_change_accepts() {
    let t = tx(
        vec![inp(COV, COLL, 200)],
        vec![out(BURN, OPT, 2), out(BURN, GRA, 2)],
    );
    accept(&t, cancellation(false, 2, 200));
}

#[test]
fn cancel_rejects_change_borrow() {
    let t = tx(
        vec![inp(COV, COLL, 150)],
        vec![out(COV, COLL, 0), out(BURN, OPT, 2), out(BURN, GRA, 2)],
    );
    reject(&t, cancellation(true, 2, 200));
}

#[test]
fn cancel_rejects_non_exact_ratio() {
    let t = tx(
        vec![inp(COV, COLL, 500)],
        vec![out(COV, COLL, 350), out(BURN, OPT, 2), out(BURN, GRA, 2)],
    );
    reject(&t, cancellation(true, 2, 150));
}

#[test]
fn cancel_rejects_change_to_wrong_script() {
    let t = tx(
        vec![inp(COV, COLL, 500)],
        vec![out(OTHER, COLL, 300), out(BURN, OPT, 2), out(BURN, GRA, 2)],
    );
    reject(&t, cancellation(true, 2, 200));
}

#[test]
fn cancel_rejects_change_wrong_nominal_asset() {
    let t = tx(
        vec![inp(COV, COLL, 500)],
        vec![out(COV, OTHER_ASSET, 300), out(BURN, OPT, 2), out(BURN, GRA, 2)],
    );
    reject(&t, cancellation(true, 2, 200));
}

#[test]
fn cancel_rejects_missing_grantor_burn() {
    let t = tx(
        vec![inp(COV, COLL, 500)],
        vec![out(COV, COLL, 300), out(BURN, OPT, 2), out(COV, GRA, 2)],
    );
    reject(&t, cancellation(true, 2, 200));
}

#[test]
fn cancel_no_change_rejects_surplus_input() {
    let t = tx(
        vec![inp(COV, COLL, 300)],
        vec![out(BURN, OPT, 2), out(BURN, GRA, 2)],
    );
    reject(&t, cancellation(false, 2, 200));
}

// ---------- exercise (START lock, collateral c, settlement s) ----------

fn exercise_tx(input: u64, change_out: u64, settle_out: u64, script_settle: &[u8]) -> Tx {
    tx(
        vec![inp(COV, COLL, input)],
        vec![
            out(COV, COLL, change_out),
            out(BURN, OPT, 2),
            out(script_settle, SETT, settle_out),
        ],
    )
}

fn at(mut t: Tx, lock: u32) -> Tx {
    t.lock_time = lock;
    t
}

#[test]
fn exercise_change_accepts_at_start() {
    let t = at(exercise_tx(500, 300, 100, COV), START);
    accept(&t, exercise(true, 2, 200, 100));
}

#[test]
fn exercise_change_accepts_long_after_expiry_no_upper_bound() {
    let t = at(exercise_tx(500, 300, 100, COV), EXPIRY + 1000);
    accept(&t, exercise(true, 2, 200, 100));
}

#[test]
fn exercise_no_change_accepts() {
    let t = at(
        tx(
            vec![inp(COV, COLL, 200)],
            vec![out(BURN, OPT, 2), out(COV, SETT, 100)],
        ),
        START + 1,
    );
    accept(&t, exercise(false, 2, 200, 100));
}

#[test]
fn exercise_rejects_one_second_before_start() {
    let t = at(exercise_tx(500, 300, 100, COV), START - 1);
    reject(&t, exercise(true, 2, 200, 100));
}

#[test]
fn exercise_rejects_height_style_locktime() {
    // Raw lock time below 500000000 is a height lock, not a time lock: effective time is zero.
    let t = at(exercise_tx(500, 300, 100, COV), 999);
    reject(&t, exercise(true, 2, 200, 100));
}

#[test]
fn exercise_rejects_final_sequence_disabling_locktime() {
    let mut t = at(exercise_tx(500, 300, 100, COV), START + 1);
    t.inputs[0].sequence = 0xffff_ffff;
    reject(&t, exercise(true, 2, 200, 100));
}

#[test]
fn exercise_rejects_payout_to_other_script() {
    let t = at(exercise_tx(500, 300, 100, OTHER), START);
    reject(&t, exercise(true, 2, 200, 100));
}

#[test]
fn exercise_rejects_settlement_not_exact_multiple() {
    let t = at(exercise_tx(500, 300, 60, COV), START);
    reject(&t, exercise(true, 2, 200, 60));
}

#[test]
fn exercise_rejects_missing_option_burn() {
    let t = at(
        tx(
            vec![inp(COV, COLL, 500)],
            vec![out(COV, COLL, 300), out(COV, OPT, 2), out(COV, SETT, 100)],
        ),
        START,
    );
    reject(&t, exercise(true, 2, 200, 100));
}

// ---------- settlement claim (START lock, settlement s, burn n grantor) ----------

#[test]
fn settlement_change_accepts_at_start() {
    let t = at(
        tx(
            vec![inp(COV, SETT, 150)],
            vec![out(COV, SETT, 50), out(BURN, GRA, 2)],
        ),
        START,
    );
    accept(&t, settlement(true, 2, 100));
}

#[test]
fn settlement_no_change_accepts() {
    let t = at(
        tx(vec![inp(COV, SETT, 100)], vec![out(BURN, GRA, 2)]),
        START,
    );
    accept(&t, settlement(false, 2, 100));
}

#[test]
fn settlement_rejects_before_start() {
    let t = at(
        tx(
            vec![inp(COV, SETT, 150)],
            vec![out(COV, SETT, 50), out(BURN, GRA, 2)],
        ),
        START - 1,
    );
    reject(&t, settlement(true, 2, 100));
}

#[test]
fn settlement_rejects_missing_grantor_burn() {
    let t = at(
        tx(
            vec![inp(COV, SETT, 150)],
            vec![out(COV, SETT, 50), out(COV, GRA, 2)],
        ),
        START,
    );
    reject(&t, settlement(true, 2, 100));
}

#[test]
fn settlement_rejects_non_exact_ratio() {
    let t = at(
        tx(
            vec![inp(COV, SETT, 150)],
            vec![out(COV, SETT, 90), out(BURN, GRA, 2)],
        ),
        START,
    );
    reject(&t, settlement(true, 2, 60));
}

#[test]
fn settlement_does_not_compare_input_asset_documented_limitation() {
    // The withdrawal helper reads an explicit input asset but does not compare it with the
    // nominal settlement asset, so an OPTION-asset input is accepted here.
    let t = at(
        tx(
            vec![inp(COV, OPT, 150)],
            vec![out(COV, SETT, 50), out(BURN, GRA, 2)],
        ),
        START,
    );
    accept(&t, settlement(true, 2, 100));
}

// ---------- expiry reclaim (EXPIRY lock, collateral c, burn n grantor) ----------

#[test]
fn expiry_change_accepts_at_expiry() {
    let t = at(
        tx(
            vec![inp(COV, COLL, 500)],
            vec![out(COV, COLL, 300), out(BURN, GRA, 2)],
        ),
        EXPIRY,
    );
    accept(&t, expiry(true, 2, 200));
}

#[test]
fn expiry_no_change_accepts_after_expiry() {
    let t = at(
        tx(vec![inp(COV, COLL, 200)], vec![out(BURN, GRA, 2)]),
        EXPIRY + 1,
    );
    accept(&t, expiry(false, 2, 200));
}

#[test]
fn expiry_rejects_one_second_before_expiry_even_after_start() {
    let t = at(
        tx(
            vec![inp(COV, COLL, 500)],
            vec![out(COV, COLL, 300), out(BURN, GRA, 2)],
        ),
        EXPIRY - 1,
    );
    reject(&t, expiry(true, 2, 200));
}

#[test]
fn expiry_rejects_missing_grantor_burn() {
    let t = at(
        tx(
            vec![inp(COV, COLL, 500)],
            vec![out(COV, COLL, 300), out(COV, GRA, 2)],
        ),
        EXPIRY,
    );
    reject(&t, expiry(true, 2, 200));
}

#[test]
fn expiry_rejects_non_exact_ratio() {
    let t = at(
        tx(
            vec![inp(COV, COLL, 500)],
            vec![out(COV, COLL, 300), out(BURN, GRA, 2)],
        ),
        EXPIRY,
    );
    reject(&t, expiry(true, 2, 201));
}
