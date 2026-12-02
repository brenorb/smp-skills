mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

const START: u32 = 500_001_000;
const EXPIRY: u32 = 500_002_000;
const COL: [u8; 32] = [0x11; 32];
const SET: [u8; 32] = [0x22; 32];
const OPT: [u8; 32] = [0x33; 32];
const GRA: [u8; 32] = [0x44; 32];
const OTOK: [u8; 32] = [0x55; 32];
const GTOK: [u8; 32] = [0x66; 32];
const CPC: u64 = 10;
const SPC: u64 = 5;
const S: [u8; 1] = [0x51];
const BURN: [u8; 1] = [0x6a];

fn hx(b: [u8; 32]) -> String {
    format!("0x{}", b.iter().map(|x| format!("{x:02x}")).collect::<String>())
}

fn base<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
        .param("START_TIME", &START.to_string())
        .param("EXPIRY_TIME", &EXPIRY.to_string())
        .param("COLLATERAL_ASSET_ID", &hx(COL))
        .param("SETTLEMENT_ASSET_ID", &hx(SET))
        .param("OPTION_ASSET_ID", &hx(OPT))
        .param("GRANTOR_ASSET_ID", &hx(GRA))
        .param("OPTION_REISSUANCE_TOKEN_ID", &hx(OTOK))
        .param("GRANTOR_REISSUANCE_TOKEN_ID", &hx(GTOK))
        .param("COLLATERAL_PER_CONTRACT", &CPC.to_string())
        .param("SETTLEMENT_PER_CONTRACT", &SPC.to_string())
}

fn out(asset: [u8; 32], amount: u64, script: &[u8]) -> Output {
    Output { asset, amount, script: script.to_vec() }
}
fn fee() -> Output {
    Output::fee(1_000)
}

// ---------- witness encodings ----------
fn funding_w(settle: u64) -> String {
    format!("Left(Left(({settle}, 0x{z}, 0x{z}, 0x{z}, 0x{z}, 0x{z}, 0x{z}, 0x{z}, 0x{z})))", z = "00".repeat(32))
}
fn exercise_w(change: bool, n: u64, c: u64, s: u64) -> String {
    format!("Left(Right(Left(({change}, {n}, {c}, {s}))))")
}
fn settlement_w(change: bool, n: u64, s: u64) -> String {
    format!("Left(Right(Right(({change}, {n}, {s}))))")
}
fn expiry_w(change: bool, n: u64, c: u64) -> String {
    format!("Right(Left(({change}, {n}, {c})))")
}
fn cancel_w(change: bool, n: u64, c: u64) -> String {
    format!("Right(Right(({change}, {n}, {c})))")
}

fn lock(t: u32) -> Tx {
    Tx::locktime(t)
}

// ---------- funding ----------
fn fund_tx(n: u64) -> Tx {
    let tok = |asset| Input { asset, amount: 1, issuance: Some(n), ..Default::default() };
    Tx {
        inputs: vec![tok(OTOK), tok(GTOK)],
        outputs: vec![
            out(OTOK, 1, &S),
            out(GTOK, 1, &S),
            out(COL, CPC * n, &S),
            out(OPT, n, &[0x99]),
            out(GRA, n, &[0x98]),
            fee(),
        ],
        ..Default::default()
    }
}
fn fund(tx: Tx) -> Spend<'static> {
    base().witness("PATH", &funding_w(SPC * 3)).tx(tx)
}

#[test]
fn funding_accepts_at_index_0_and_1() {
    fund(fund_tx(3)).accepts();
    fund(Tx { index: 1, ..fund_tx(3) }).accepts();
}

#[test]
fn funding_rejects_other_index() {
    let mut tx = fund_tx(3);
    tx.inputs.push(Input::default());
    fund(Tx { index: 2, ..tx }).rejects();
}

#[test]
fn funding_rejects_bad_tokens() {
    // wrong token asset in/out, wrong amount, swapped positions
    let mut t = fund_tx(3);
    t.inputs[0].asset = GTOK;
    fund(t).rejects();
    let mut t = fund_tx(3);
    t.inputs[1].asset = OTOK;
    fund(t).rejects();
    let mut t = fund_tx(3);
    t.outputs[0].asset = [0x77; 32];
    fund(t).rejects();
    let mut t = fund_tx(3);
    t.outputs[1].asset = OTOK;
    fund(t).rejects();
    let mut t = fund_tx(3);
    t.inputs[0].amount = 2;
    fund(t).rejects();
    let mut t = fund_tx(3);
    t.outputs[1].amount = 2;
    fund(t).rejects();
}

#[test]
fn funding_rejects_script_mismatches() {
    for k in 0..4 {
        let mut t = fund_tx(3);
        match k {
            0 => t.inputs[0].script = vec![0x53],
            1 => t.inputs[1].script = vec![0x53],
            2 => {
                t.outputs[0].script = vec![0x53];
                t.inputs[0].script = vec![0x53];
            }
            _ => t.outputs[2].script = vec![0x53],
        }
        fund(t).rejects();
    }
}

#[test]
fn funding_issuance_checks() {
    let mut t = fund_tx(3);
    t.inputs[1].issuance = Some(4);
    fund(t).rejects();
    let mut t = fund_tx(3);
    t.inputs[0].issuance = Some(4);
    fund(t).rejects();
    let mut t = fund_tx(3);
    t.inputs[0].issuance = None;
    fund(t).rejects();
    let mut t = fund_tx(3);
    t.inputs[1].issuance = None;
    fund(t).rejects();
}

#[test]
fn funding_amount_checks() {
    let mut t = fund_tx(3);
    t.outputs[2].amount = 31;
    fund(t).rejects();
    let mut t = fund_tx(3);
    t.outputs[2].amount = 29;
    fund(t).rejects();
    let mut t = fund_tx(3);
    t.outputs[2].asset = SET;
    fund(t).rejects();
    base().witness("PATH", &funding_w(16)).tx(fund_tx(3)).rejects();
    base().witness("PATH", &funding_w(14)).tx(fund_tx(3)).rejects();
    let mut t = fund_tx(3);
    t.outputs[3].amount = 2;
    fund(t).rejects();
    let mut t = fund_tx(3);
    t.outputs[3].asset = GRA;
    fund(t).rejects();
    let mut t = fund_tx(3);
    t.outputs[4].amount = 4;
    fund(t).rejects();
    let mut t = fund_tx(3);
    t.outputs[4].asset = OPT;
    fund(t).rejects();
    // missing output 4
    let mut t = fund_tx(3);
    t.outputs.remove(4);
    t.outputs.remove(3);
    fund(t).rejects();
}

#[test]
fn funding_does_not_need_settlement_or_other_policy() {
    // extra inputs/outputs, arbitrary destinations of option/grantor outputs
    let mut t = fund_tx(3);
    t.inputs.push(Input::default());
    t.outputs.push(Output::default());
    fund(t).accepts();
}

// ---------- withdrawal-based branches ----------
// input 0: collateral 100 (or settlement), output 0 change at same script.
fn col_in(amount: u64) -> Input {
    Input { asset: COL, amount, ..Default::default() }
}

fn cancel_tx(change: bool, rest: u64) -> Tx {
    let mut outputs = vec![];
    if change {
        outputs.push(out(COL, rest, &S));
    }
    outputs.push(out(OPT, 3, &BURN));
    outputs.push(out(GRA, 3, &[0x6a, 0x01, 0x02]));
    outputs.push(fee());
    Tx { inputs: vec![col_in(100)], outputs, ..Default::default() }
}

#[test]
fn cancellation_accepts() {
    base().witness("PATH", &cancel_w(true, 3, 30)).tx(cancel_tx(true, 70)).accepts();
    base().witness("PATH", &cancel_w(false, 3, 100)).tx(Tx { inputs: vec![col_in(100)], ..cancel_tx(false, 0) }).rejects(); // 100/10 = 10 != 3
    let mut t = cancel_tx(false, 0);
    t.outputs[0].amount = 10;
    t.outputs[1].amount = 10;
    base().witness("PATH", &cancel_w(false, 10, 100)).tx(t).accepts();
}

#[test]
fn cancellation_zero_change_and_no_time_condition() {
    let mut t = cancel_tx(true, 0);
    t.outputs[1].amount = 10;
    t.outputs[2].amount = 10;
    base().witness("PATH", &cancel_w(true, 10, 100)).tx(t).accepts();
    // locktime irrelevant, any sequence
    base().witness("PATH", &cancel_w(true, 3, 30)).tx(Tx { locktime: 7, ..cancel_tx(true, 70) }).accepts();
}

#[test]
fn cancellation_does_not_inspect_input_asset() {
    let mut t = cancel_tx(true, 70);
    t.inputs[0].asset = [0xee; 32];
    base().witness("PATH", &cancel_w(true, 3, 30)).tx(t).accepts();
}

#[test]
fn cancellation_rejections() {
    let w = |c, n, x| base().witness("PATH", &cancel_w(c, n, x));
    // wrong ratio
    w(true, 3, 31).tx(cancel_tx(true, 69)).rejects();
    w(true, 4, 30).tx(cancel_tx(true, 70)).rejects();
    // borrow
    let mut t = cancel_tx(true, 0);
    t.inputs[0].amount = 20;
    w(true, 3, 30).tx(t).rejects();
    // wrong change amount / script / asset
    w(true, 3, 30).tx(cancel_tx(true, 71)).rejects();
    let mut t = cancel_tx(true, 70);
    t.outputs[0].script = vec![0x52];
    w(true, 3, 30).tx(t).rejects();
    let mut t = cancel_tx(true, 70);
    t.outputs[0].asset = SET;
    w(true, 3, 30).tx(t).rejects();
    // no change: amount must equal input
    w(false, 3, 30).tx(cancel_tx(false, 0)).rejects();
    // burns: wrong asset, amount, not a null datum
    let mut t = cancel_tx(true, 70);
    t.outputs[1].asset = GRA;
    w(true, 3, 30).tx(t).rejects();
    let mut t = cancel_tx(true, 70);
    t.outputs[2].amount = 2;
    w(true, 3, 30).tx(t).rejects();
    let mut t = cancel_tx(true, 70);
    t.outputs[1].script = vec![0x52];
    w(true, 3, 30).tx(t).rejects();
    let mut t = cancel_tx(true, 70);
    t.outputs[2].script = vec![0x52];
    w(true, 3, 30).tx(t).rejects();
    // confidential/missing outputs
    let mut t = cancel_tx(true, 70);
    t.outputs.truncate(2);
    w(true, 3, 30).tx(t).rejects();
    // not input 0
    let mut t = cancel_tx(true, 70);
    t.inputs.push(Input::default());
    w(true, 3, 30).tx(Tx { index: 1, ..t }).rejects();
}

fn exercise_tx(change: bool, rest: u64, pay_script: &[u8]) -> Tx {
    let mut outputs = vec![];
    if change {
        outputs.push(out(COL, rest, &S));
    }
    outputs.push(out(OPT, 3, &BURN));
    outputs.push(out(SET, 15, pay_script));
    outputs.push(fee());
    Tx { inputs: vec![col_in(100)], outputs, locktime: START, ..Default::default() }
}

#[test]
fn exercise_accepts() {
    base().witness("PATH", &exercise_w(true, 3, 30, 15)).tx(exercise_tx(true, 70, &S)).accepts();
    let mut t = exercise_tx(false, 0, &S);
    t.outputs[0].amount = 10;
    t.outputs[1].amount = 50;
    t.locktime = START + 5;
    base().witness("PATH", &exercise_w(false, 10, 100, 50)).tx(t).accepts();
}

#[test]
fn exercise_time_rules() {
    let w = || base().witness("PATH", &exercise_w(true, 3, 30, 15));
    w().tx(Tx { locktime: START - 1, ..exercise_tx(true, 70, &S) }).rejects();
    w().tx(Tx { locktime: 1_000, ..exercise_tx(true, 70, &S) }).rejects(); // height unit
    w().tx(Tx { locktime: 0, ..exercise_tx(true, 70, &S) }).rejects();
    // all sequences final => effective lock zero
    let mut t = exercise_tx(true, 70, &S);
    t.inputs[0].sequence = 0xffff_ffff;
    w().tx(t).rejects();
    // no upper bound
    w().tx(Tx { locktime: EXPIRY + 10_000, ..exercise_tx(true, 70, &S) }).accepts();
}

#[test]
fn exercise_rejections() {
    let w = |c, n, x, s| base().witness("PATH", &exercise_w(c, n, x, s));
    w(true, 3, 30, 16).tx(exercise_tx(true, 70, &S)).rejects();
    w(true, 3, 31, 15).tx(exercise_tx(true, 69, &S)).rejects();
    w(true, 3, 30, 15).tx(exercise_tx(true, 70, &[0x52])).rejects(); // payout not at input 0's script
    let mut t = exercise_tx(true, 70, &S);
    t.outputs[1].script = vec![0x52];
    w(true, 3, 30, 15).tx(t).rejects(); // option not burned
    let mut t = exercise_tx(true, 70, &S);
    t.outputs[1].amount = 2;
    w(true, 3, 30, 15).tx(t).rejects();
    let mut t = exercise_tx(true, 70, &S);
    t.outputs[2].asset = COL;
    w(true, 3, 30, 15).tx(t).rejects();
    let mut t = exercise_tx(true, 70, &S);
    t.outputs[1].asset = GRA;
    w(true, 3, 30, 15).tx(t).rejects();
    w(true, 3, 30, 15).tx(exercise_tx(true, 71, &S)).rejects();
    // no-change layout with change witness mismatch
    w(false, 3, 30, 15).tx(exercise_tx(false, 0, &S)).rejects();
    // not input 0
    let mut t = exercise_tx(true, 70, &S);
    t.inputs.push(Input::default());
    w(true, 3, 30, 15).tx(Tx { index: 1, ..t }).rejects();
}

fn settle_tx(change: bool, rest: u64) -> Tx {
    let mut outputs = vec![];
    if change {
        outputs.push(out(SET, rest, &S));
    }
    outputs.push(out(GRA, 3, &BURN));
    outputs.push(fee());
    Tx { inputs: vec![Input { asset: SET, amount: 50, ..Default::default() }], outputs, locktime: START, ..Default::default() }
}

#[test]
fn settlement_accepts_and_rejects() {
    let w = |c, n, s| base().witness("PATH", &settlement_w(c, n, s));
    w(true, 3, 15).tx(settle_tx(true, 35)).accepts();
    let mut t = settle_tx(false, 0);
    t.outputs[0].amount = 10;
    w(false, 10, 50).tx(t).accepts();
    w(true, 3, 16).tx(settle_tx(true, 34)).rejects();
    w(true, 3, 15).tx(Tx { locktime: START - 1, ..settle_tx(true, 35) }).rejects();
    w(true, 3, 15).tx(settle_tx(true, 36)).rejects();
    w(true, 4, 15).tx(settle_tx(true, 35)).rejects();
    let mut t = settle_tx(true, 35);
    t.outputs[0].asset = COL;
    w(true, 3, 15).tx(t).rejects();
    let mut t = settle_tx(true, 35);
    t.outputs[1].asset = OPT;
    w(true, 3, 15).tx(t).rejects();
    let mut t = settle_tx(true, 35);
    t.outputs[1].script = vec![0x51];
    w(true, 3, 15).tx(t).rejects();
    let mut t = settle_tx(true, 35);
    t.outputs[1].amount = 4;
    w(true, 3, 15).tx(t).rejects();
    let mut t = settle_tx(true, 35);
    t.inputs[0].amount = 10;
    w(true, 3, 15).tx(t).rejects(); // borrow
    w(false, 3, 15).tx(settle_tx(false, 0)).rejects(); // 15 != input 50
    let mut t = settle_tx(true, 35);
    t.inputs.push(Input::default());
    w(true, 3, 15).tx(Tx { index: 1, ..t }).rejects();
    // no upper expiry
    w(true, 3, 15).tx(Tx { locktime: EXPIRY + 1, ..settle_tx(true, 35) }).accepts();
}

fn expiry_tx(change: bool, rest: u64) -> Tx {
    Tx { locktime: EXPIRY, inputs: vec![col_in(100)], outputs: {
        let mut o = vec![];
        if change {
            o.push(out(COL, rest, &S));
        }
        o.push(out(GRA, 3, &BURN));
        o.push(fee());
        o
    }, ..Default::default() }
}

#[test]
fn expiry_accepts_and_rejects() {
    let w = |c, n, x| base().witness("PATH", &expiry_w(c, n, x));
    w(true, 3, 30).tx(expiry_tx(true, 70)).accepts();
    let mut t = expiry_tx(false, 0);
    t.outputs[0].amount = 10;
    w(false, 10, 100).tx(t).accepts();
    w(true, 3, 30).tx(Tx { locktime: START + 10, ..expiry_tx(true, 70) }).rejects();
    w(true, 3, 30).tx(Tx { locktime: EXPIRY - 1, ..expiry_tx(true, 70) }).rejects();
    w(true, 3, 30).tx(Tx { locktime: 5, ..expiry_tx(true, 70) }).rejects();
    w(true, 3, 31).tx(expiry_tx(true, 69)).rejects();
    w(true, 3, 30).tx(expiry_tx(true, 60)).rejects();
    w(false, 3, 30).tx(expiry_tx(false, 0)).rejects();
    let mut t = expiry_tx(true, 70);
    t.outputs[1].asset = OPT;
    w(true, 3, 30).tx(t).rejects();
    let mut t = expiry_tx(true, 70);
    t.outputs[1].script = vec![0x51];
    w(true, 3, 30).tx(t).rejects();
    let mut t = expiry_tx(true, 70);
    t.outputs[1].amount = 2;
    w(true, 3, 30).tx(t).rejects();
    let mut t = expiry_tx(true, 70);
    t.outputs[0].script = vec![0x52];
    w(true, 3, 30).tx(t).rejects();
    let mut t = expiry_tx(true, 70);
    t.inputs.push(Input::default());
    w(true, 3, 30).tx(Tx { index: 1, ..t }).rejects();
    let _ = lock(0);
}

#[test]
fn zero_ratio_parameter_semantics() {
    // COLLATERAL_PER_CONTRACT = 0: exact_ratio passes only for c = 0 and n = 0
    let mk = |c: u64, n: u64| {
        base()
            .param("COLLATERAL_PER_CONTRACT", "0")
            .witness("PATH", &expiry_w(true, n, c))
    };
    let mut t = expiry_tx(true, 100);
    t.outputs[1].amount = 0;
    mk(0, 0).tx(t).accepts();
    let mut t = expiry_tx(true, 70);
    t.outputs[1].amount = 3;
    mk(30, 3).tx(t).rejects();
    let mut t = expiry_tx(true, 100);
    t.outputs[1].amount = 1;
    mk(0, 1).tx(t).rejects();
}
