//! Acceptance/rejection execution tests for the five-branch option covenant.
//! Deployment (see common::params): START_TIME=100, EXPIRY_TIME=200,
//! COLLATERAL_PER_CONTRACT=1000, SETTLEMENT_PER_CONTRACT=500.
mod common;
use common::*;

const SOURCE: &str = include_str!("../simf/contract.simf");

// asset tags used by params(): collateral, settlement, option, grantor, option-reissuance, grantor-reissuance
const COLL: u8 = 0x11;
const SETT: u8 = 0x22;
const OPT: u8 = 0x33;
const GRA: u8 = 0x44;
const OPT_R: u8 = 0x55;
const GRA_R: u8 = 0x66;
const COV: u8 = 0xc0; // covenant script tag
const OTHER: u8 = 0xa0; // unrelated script tag
const NONFINAL: u32 = 0xfffffffe;
const FINAL: u32 = 0xffffffff;

fn script(tag: u8) -> Vec<u8> {
    vec![0x51, tag]
}

fn cov_io(pos: Pos) -> Io {
    Io { script: script(COV), pos }
}

fn other_io(pos: Pos) -> Io {
    Io { script: script(OTHER), pos }
}

/// Burn output: OP_RETURN script (output_null_datum is Some).
fn burn(asset: u8, amount: u64) -> Io {
    Io { script: vec![0x6a], pos: Pos::Explicit { asset, amount } }
}

fn ex(asset: u8, amount: u64) -> Pos {
    Pos::Explicit { asset, amount }
}

fn cov_in(pos: Pos, issuance: Option<u64>) -> In {
    In { io: cov_io(pos), issuance, sequence: NONFINAL }
}

fn spec(inputs: Vec<In>, outputs: Vec<Io>, lock_time: u32) -> Spec {
    Spec { inputs, outputs, lock_time, index: 0 }
}

// ---- witness encodings (Either<Either<Funding,Either<Exercise,Settle>>,Either<Expiry,Cancel>>) ----

fn funding_w(expected: u64, bfs: [[u8; 32]; 8]) -> String {
    let b: Vec<String> = bfs.iter().map(|x| hx(x)).collect();
    format!(
        "Left(Left(({}, {}, {}, {}, {}, {}, {}, {}, {})))",
        expected, b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]
    )
}

fn exercise_w(change: bool, n: u64, c: u64, s: u64) -> String {
    format!("Left(Right(Left(({change}, {n}, {c}, {s}))))")
}

fn settle_w(change: bool, n: u64, s: u64) -> String {
    format!("Left(Right(Right(({change}, {n}, {s}))))")
}

fn expire_w(change: bool, n: u64, c: u64) -> String {
    format!("Right(Left(({change}, {n}, {c})))")
}

fn cancel_w(change: bool, n: u64, c: u64) -> String {
    format!("Right(Right(({change}, {n}, {c})))")
}

const ZERO8: [[u8; 32]; 8] = [[0; 32]; 8];

fn accept(s: &Spec, w: &str) {
    if let Err(e) = evaluate(SOURCE, s, w) {
        panic!("expected acceptance, got: {e}");
    }
}

fn reject(s: &Spec, w: &str) {
    match evaluate(SOURCE, s, w) {
        Ok(()) => panic!("expected rejection, but the program accepted"),
        Err(e) => assert!(e.starts_with("execution:"), "unexpected failure stage: {e}"),
    }
}

// ---------------- Funding ----------------

fn funding_spec() -> Spec {
    spec(
        vec![
            cov_in(ex(OPT_R, 1), Some(3)),
            cov_in(ex(GRA_R, 1), Some(3)),
        ],
        vec![
            cov_io(ex(OPT_R, 1)),
            cov_io(ex(GRA_R, 1)),
            cov_io(ex(COLL, 3000)),
            other_io(ex(OPT, 3)),
            other_io(ex(GRA, 3)),
        ],
        0,
    )
}

#[test]
fn funding_explicit_accepts() {
    accept(&funding_spec(), &funding_w(1500, ZERO8));
}

#[test]
fn funding_index_two_rejected() {
    let mut s = funding_spec();
    s.inputs.push(In { io: other_io(ex(COLL, 1)), issuance: None, sequence: NONFINAL });
    s.index = 2;
    reject(&s, &funding_w(1500, ZERO8));
}

#[test]
fn funding_grantor_issuance_mismatch_rejected() {
    let mut s = funding_spec();
    s.inputs[1].issuance = Some(2);
    reject(&s, &funding_w(1500, ZERO8));
}

#[test]
fn funding_collateral_not_per_contract_rejected() {
    let mut s = funding_spec();
    s.outputs[2] = cov_io(ex(COLL, 2999));
    reject(&s, &funding_w(1500, ZERO8));
}

#[test]
fn funding_settlement_not_per_contract_rejected() {
    reject(&funding_spec(), &funding_w(1501, ZERO8));
}

#[test]
fn funding_collateral_script_mismatch_rejected() {
    let mut s = funding_spec();
    s.outputs[2] = other_io(ex(COLL, 3000));
    reject(&s, &funding_w(1500, ZERO8));
}

#[test]
fn funding_wrong_option_token_input_rejected() {
    let mut s = funding_spec();
    s.inputs[0].io.pos = ex(COLL, 1);
    reject(&s, &funding_w(1500, ZERO8));
}

#[test]
fn funding_reissuance_output_amount_two_rejected() {
    let mut s = funding_spec();
    s.outputs[0] = cov_io(ex(OPT_R, 2));
    reject(&s, &funding_w(1500, ZERO8));
}

#[test]
fn funding_option_output_wrong_asset_rejected() {
    let mut s = funding_spec();
    s.outputs[3] = other_io(ex(GRA, 3));
    reject(&s, &funding_w(1500, ZERO8));
}

fn funding_conf_spec(value_amount_for_output_token: u64) -> Spec {
    spec(
        vec![
            cov_in(Pos::Conf { asset: OPT_R, abf: scalar(7), vbf: scalar(8), amount: 1 }, Some(3)),
            cov_in(Pos::Conf { asset: GRA_R, abf: scalar(9), vbf: scalar(10), amount: 1 }, Some(3)),
        ],
        vec![
            cov_io(Pos::Conf { asset: OPT_R, abf: scalar(11), vbf: scalar(12), amount: value_amount_for_output_token }),
            cov_io(Pos::Conf { asset: GRA_R, abf: scalar(13), vbf: scalar(14), amount: 1 }),
            cov_io(ex(COLL, 3000)),
            other_io(ex(OPT, 3)),
            other_io(ex(GRA, 3)),
        ],
        0,
    )
}

fn funding_conf_w() -> String {
    funding_w(1500, [scalar(7), scalar(8), scalar(9), scalar(10), scalar(11), scalar(12), scalar(13), scalar(14)])
}

#[test]
fn funding_confidential_reissuance_accepts() {
    accept(&funding_conf_spec(1), &funding_conf_w());
}

#[test]
fn funding_confidential_value_commitment_wrong_amount_rejected() {
    // output 0 commitment encodes amount 2 rather than the token amount 1
    reject(&funding_conf_spec(2), &funding_conf_w());
}

#[test]
fn funding_confidential_wrong_blinding_rejected() {
    // witness output option asset blinding differs from the committed one
    let w = funding_w(1500, [scalar(7), scalar(8), scalar(9), scalar(10), scalar(99), scalar(12), scalar(13), scalar(14)]);
    reject(&funding_conf_spec(1), &w);
}

// ---------------- Cancellation ----------------

#[test]
fn cancel_change_true_accepts() {
    let s = spec(
        vec![cov_in(ex(COLL, 3000), None)],
        vec![cov_io(ex(COLL, 0)), burn(OPT, 3), burn(GRA, 3)],
        0,
    );
    accept(&s, &cancel_w(true, 3, 3000));
}

#[test]
fn cancel_change_false_accepts() {
    let s = spec(
        vec![cov_in(ex(COLL, 3000), None)],
        vec![burn(OPT, 3), burn(GRA, 3)],
        0,
    );
    accept(&s, &cancel_w(false, 3, 3000));
}

#[test]
fn cancel_partial_with_change_accepts() {
    let s = spec(
        vec![cov_in(ex(COLL, 3000), None)],
        vec![cov_io(ex(COLL, 1000)), burn(OPT, 2), burn(GRA, 2)],
        0,
    );
    accept(&s, &cancel_w(true, 2, 2000));
}

#[test]
fn cancel_change_wrong_script_rejected() {
    let s = spec(
        vec![cov_in(ex(COLL, 3000), None)],
        vec![other_io(ex(COLL, 0)), burn(OPT, 3), burn(GRA, 3)],
        0,
    );
    reject(&s, &cancel_w(true, 3, 3000));
}

#[test]
fn cancel_change_amount_wrong_rejected() {
    let s = spec(
        vec![cov_in(ex(COLL, 3000), None)],
        vec![cov_io(ex(COLL, 1)), burn(OPT, 2), burn(GRA, 2)],
        0,
    );
    reject(&s, &cancel_w(true, 2, 2000));
}

#[test]
fn cancel_burn_not_op_return_rejected() {
    let s = spec(
        vec![cov_in(ex(COLL, 3000), None)],
        vec![cov_io(ex(COLL, 0)), other_io(ex(OPT, 3)), burn(GRA, 3)],
        0,
    );
    reject(&s, &cancel_w(true, 3, 3000));
}

#[test]
fn cancel_burn_amount_mismatch_rejected() {
    let s = spec(
        vec![cov_in(ex(COLL, 3000), None)],
        vec![burn(OPT, 2), burn(GRA, 3)],
        0,
    );
    reject(&s, &cancel_w(false, 3, 3000));
}

#[test]
fn cancel_no_change_withdrawal_not_full_rejected() {
    let s = spec(
        vec![cov_in(ex(COLL, 3000), None)],
        vec![burn(OPT, 2), burn(GRA, 2)],
        0,
    );
    reject(&s, &cancel_w(false, 2, 2000));
}

#[test]
fn cancel_change_borrow_rejected() {
    // withdrawal 4000 from input 3000: subtraction borrows
    let s = spec(
        vec![cov_in(ex(COLL, 3000), None)],
        vec![cov_io(ex(COLL, 0)), burn(OPT, 4), burn(GRA, 4)],
        0,
    );
    reject(&s, &cancel_w(true, 4, 4000));
}

#[test]
fn cancel_not_at_input_zero_rejected() {
    let mut s = spec(
        vec![
            In { io: other_io(ex(COLL, 3000)), issuance: None, sequence: NONFINAL },
            cov_in(ex(COLL, 3000), None),
        ],
        vec![cov_io(ex(COLL, 0)), burn(OPT, 3), burn(GRA, 3)],
        0,
    );
    s.index = 1;
    reject(&s, &cancel_w(true, 3, 3000));
}

// ---------------- Exercise (lock >= START_TIME=100) ----------------

#[test]
fn exercise_change_accepts() {
    let s = spec(
        vec![cov_in(ex(COLL, 3000), None)],
        vec![cov_io(ex(COLL, 0)), burn(OPT, 3), cov_io(ex(SETT, 1500))],
        100,
    );
    accept(&s, &exercise_w(true, 3, 3000, 1500));
}

#[test]
fn exercise_no_change_accepts() {
    let s = spec(
        vec![cov_in(ex(COLL, 3000), None)],
        vec![burn(OPT, 3), cov_io(ex(SETT, 1500))],
        150,
    );
    accept(&s, &exercise_w(false, 3, 3000, 1500));
}

#[test]
fn exercise_before_start_rejected() {
    let s = spec(
        vec![cov_in(ex(COLL, 3000), None)],
        vec![cov_io(ex(COLL, 0)), burn(OPT, 3), cov_io(ex(SETT, 1500))],
        99,
    );
    reject(&s, &exercise_w(true, 3, 3000, 1500));
}

#[test]
fn exercise_final_sequence_disables_lock_rejected() {
    let mut s = spec(
        vec![cov_in(ex(COLL, 3000), None)],
        vec![cov_io(ex(COLL, 0)), burn(OPT, 3), cov_io(ex(SETT, 1500))],
        100,
    );
    s.inputs[0].sequence = FINAL;
    reject(&s, &exercise_w(true, 3, 3000, 1500));
}

#[test]
fn exercise_settlement_not_per_contract_rejected() {
    let s = spec(
        vec![cov_in(ex(COLL, 3000), None)],
        vec![cov_io(ex(COLL, 0)), burn(OPT, 3), cov_io(ex(SETT, 1000))],
        100,
    );
    reject(&s, &exercise_w(true, 3, 3000, 1000));
}

#[test]
fn exercise_settlement_output_wrong_script_rejected() {
    let s = spec(
        vec![cov_in(ex(COLL, 3000), None)],
        vec![cov_io(ex(COLL, 0)), burn(OPT, 3), other_io(ex(SETT, 1500))],
        100,
    );
    reject(&s, &exercise_w(true, 3, 3000, 1500));
}

// ---------------- Settlement claim (lock >= START_TIME=100) ----------------

#[test]
fn settle_change_accepts() {
    let s = spec(
        vec![cov_in(ex(SETT, 1500), None)],
        vec![cov_io(ex(SETT, 0)), burn(GRA, 3)],
        100,
    );
    accept(&s, &settle_w(true, 3, 1500));
}

#[test]
fn settle_no_change_accepts() {
    let s = spec(vec![cov_in(ex(SETT, 1500), None)], vec![burn(GRA, 3)], 100);
    accept(&s, &settle_w(false, 3, 1500));
}

#[test]
fn settle_before_start_rejected() {
    let s = spec(vec![cov_in(ex(SETT, 1500), None)], vec![burn(GRA, 3)], 99);
    reject(&s, &settle_w(false, 3, 1500));
}

#[test]
fn settle_wrong_burn_asset_rejected() {
    let s = spec(vec![cov_in(ex(SETT, 1500), None)], vec![burn(OPT, 3)], 100);
    reject(&s, &settle_w(false, 3, 1500));
}

#[test]
fn settle_wrong_ratio_rejected() {
    let s = spec(vec![cov_in(ex(SETT, 1000), None)], vec![burn(GRA, 2)], 100);
    reject(&s, &settle_w(false, 2, 1000));
}

// ---------------- Expiry reclaim (lock >= EXPIRY_TIME=200) ----------------

#[test]
fn expire_change_accepts() {
    let s = spec(
        vec![cov_in(ex(COLL, 3000), None)],
        vec![cov_io(ex(COLL, 0)), burn(GRA, 3)],
        200,
    );
    accept(&s, &expire_w(true, 3, 3000));
}

#[test]
fn expire_no_change_accepts() {
    let s = spec(vec![cov_in(ex(COLL, 3000), None)], vec![burn(GRA, 3)], 250);
    accept(&s, &expire_w(false, 3, 3000));
}

#[test]
fn expire_before_expiry_time_rejected() {
    // 150 passes START_TIME but not EXPIRY_TIME
    let s = spec(vec![cov_in(ex(COLL, 3000), None)], vec![burn(GRA, 3)], 150);
    reject(&s, &expire_w(false, 3, 3000));
}

#[test]
fn expire_no_change_partial_rejected() {
    let s = spec(vec![cov_in(ex(COLL, 3000), None)], vec![burn(GRA, 2)], 200);
    reject(&s, &expire_w(false, 2, 2000));
}

#[test]
fn expire_burn_must_be_grantor_rejected() {
    let s = spec(vec![cov_in(ex(COLL, 3000), None)], vec![burn(OPT, 3)], 200);
    reject(&s, &expire_w(false, 3, 3000));
}
