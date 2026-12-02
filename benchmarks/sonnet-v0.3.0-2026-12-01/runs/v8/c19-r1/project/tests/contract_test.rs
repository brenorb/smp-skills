mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

fn h(b: u8) -> String {
    format!("0x{}", hex::encode([b; 32]))
}
const OPT_TOKEN: u8 = 0x21;
const GRA_TOKEN: u8 = 0x22;
const COLL: u8 = 0x31;
const SETT: u8 = 0x32;
const OPT: u8 = 0x41;
const GRA: u8 = 0x42;

fn spend<'a>(path: &str) -> Spend<'a> {
    Spend::new(&flat())
        .param("START_TIME", "1700000000")
        .param("EXPIRY_TIME", "1800000000")
        .param("COLLATERAL_ASSET", &h(COLL))
        .param("SETTLEMENT_ASSET", &h(SETT))
        .param("OPTION_ASSET", &h(OPT))
        .param("GRANTOR_ASSET", &h(GRA))
        .param("OPTION_TOKEN", &h(OPT_TOKEN))
        .param("GRANTOR_TOKEN", &h(GRA_TOKEN))
        .param("COLLATERAL_PER_CONTRACT", "100")
        .param("SETTLEMENT_PER_CONTRACT", "50")
        .witness("PATH", path)
}

fn flat() -> String {
    let _ = SOURCE;
    simplex_contract::artifacts::contract::ContractProgram::SOURCE.to_string()
}

fn out(asset: u8, amount: u64, script: u8) -> Output {
    Output { asset: [asset; 32], amount, script: vec![script] }
}
fn inp(asset: u8, amount: u64, script: u8) -> Input {
    Input { asset: [asset; 32], amount, script: vec![script], ..Default::default() }
}
const BURN: u8 = 0x6a;
const ST: u32 = 1_700_000_000;
const ET: u32 = 1_800_000_000;

// ---------- Funding ----------
const FUND: &str = "Left(Left((250, 0, 0, 0, 0, 0, 0, 0, 0)))";

fn funding_tx() -> Tx {
    Tx {
        inputs: vec![
            Input { issuance: Some(5), ..inp(OPT_TOKEN, 1, 0x51) },
            Input { issuance: Some(5), ..inp(GRA_TOKEN, 1, 0x51) },
        ],
        outputs: vec![
            out(OPT_TOKEN, 1, 0x51),
            out(GRA_TOKEN, 1, 0x51),
            out(COLL, 500, 0x51),
            out(OPT, 5, 0x60),
            out(GRA, 5, 0x61),
            Output::fee(1_000),
        ],
        ..Default::default()
    }
}

#[test]
fn funding_accepts() {
    spend(FUND).tx(funding_tx()).accepts();
    // executing from input 1 is also allowed
    spend(FUND).tx(Tx { index: 1, ..funding_tx() }).accepts();
}

#[test]
fn funding_zero_quantity_accepts() {
    // n = 0, c = 0, settlement 0: passes exact_ratio(0, x, 0)
    let mut t = funding_tx();
    t.inputs[0].issuance = Some(0);
    t.inputs[1].issuance = Some(0);
    t.outputs[2].amount = 0;
    t.outputs[3].amount = 0;
    t.outputs[4].amount = 0;
    spend("Left(Left((0, 0, 0, 0, 0, 0, 0, 0, 0)))").tx(t).accepts();
}

#[test]
fn funding_rejections() {
    let base = funding_tx();
    // wrong current index
    let mut t = base.clone();
    t.inputs.push(inp(1, 10, 0x51));
    t.index = 2;
    spend(FUND).tx(t).rejects();
    // wrong settlement witness
    spend("Left(Left((251, 0, 0, 0, 0, 0, 0, 0, 0)))").tx(base.clone()).rejects();
    spend("Left(Left((0, 0, 0, 0, 0, 0, 0, 0, 0)))").tx(base.clone()).rejects();
    // collateral amount not exact
    let mut t = base.clone();
    t.outputs[2].amount = 501;
    spend(FUND).tx(t).rejects();
    // collateral asset wrong
    let mut t = base.clone();
    t.outputs[2].asset = [SETT; 32];
    spend(FUND).tx(t).rejects();
    // issuance amounts differ
    let mut t = base.clone();
    t.inputs[1].issuance = Some(4);
    spend(FUND).tx(t).rejects();
    // missing issuance
    let mut t = base.clone();
    t.inputs[0].issuance = None;
    spend(FUND).tx(t).rejects();
    // option / grantor outputs
    let mut t = base.clone();
    t.outputs[3].amount = 4;
    spend(FUND).tx(t).rejects();
    let mut t = base.clone();
    t.outputs[4].asset = [OPT; 32];
    spend(FUND).tx(t).rejects();
    // token positions
    let mut t = base.clone();
    t.inputs[0].asset = [GRA_TOKEN; 32];
    spend(FUND).tx(t).rejects();
    let mut t = base.clone();
    t.inputs[1].amount = 2;
    spend(FUND).tx(t).rejects();
    let mut t = base.clone();
    t.outputs[0].amount = 2;
    spend(FUND).tx(t).rejects();
    let mut t = base.clone();
    t.outputs[1].asset = [OPT_TOKEN; 32];
    spend(FUND).tx(t).rejects();
    // scripts
    let mut t = base.clone();
    t.outputs[0].script = vec![0x53];
    spend(FUND).tx(t).rejects();
    let mut t = base.clone();
    t.inputs[1].script = vec![0x53];
    spend(FUND).tx(t).rejects();
    let mut t = base.clone();
    t.outputs[2].script = vec![0x53];
    spend(FUND).tx(t).rejects();
    // missing output 4
    let mut t = base.clone();
    t.outputs.remove(4);
    spend(FUND).tx(t).rejects();
}

#[test]
fn funding_unconstrained_things_accept() {
    // scripts of outputs 3/4, other fees, extra inputs unconstrained
    let mut t = funding_tx();
    t.outputs[3].script = vec![0x70];
    t.outputs[4].script = vec![0x71];
    t.inputs.push(inp(1, 77, 0x99));
    spend(FUND).tx(t).accepts();
    // all three scripts can be anything as long as they match
    let mut t = funding_tx();
    for i in 0..3 {
        t.outputs[i].script = vec![0x77];
    }
    t.inputs[0].script = vec![0x77];
    t.inputs[1].script = vec![0x77];
    spend(FUND).tx(t).accepts();
}

// ---------- Cancellation ----------
const CANCEL_CHANGE: &str = "Right(Right((true, 5, 500)))";
const CANCEL_FULL: &str = "Right(Right((false, 5, 1000)))";

fn cancel_tx(change: bool) -> Tx {
    if change {
        Tx {
            inputs: vec![inp(COLL, 1000, 0x51)],
            outputs: vec![out(COLL, 500, 0x51), out(OPT, 5, BURN), out(GRA, 5, BURN), Output::fee(1_000)],
            ..Default::default()
        }
    } else {
        Tx {
            inputs: vec![inp(COLL, 1000, 0x51)],
            outputs: vec![out(OPT, 10, BURN), out(GRA, 10, BURN), Output::fee(1_000)],
            ..Default::default()
        }
    }
}

#[test]
fn cancellation_accepts() {
    spend(CANCEL_CHANGE).tx(cancel_tx(true)).accepts();
    // no time condition: locktime 0 above, also any
    spend(CANCEL_CHANGE).tx(Tx { locktime: 9, ..cancel_tx(true) }).accepts();
    // change output with zero change
    let mut t = cancel_tx(true);
    t.inputs[0].amount = 500;
    t.outputs[0].amount = 0;
    spend(CANCEL_CHANGE).tx(t).accepts();
    // no change: whole input
    let mut t = cancel_tx(false);
    t.outputs[0].amount = 10;
    spend("Right(Right((false, 10, 1000)))").tx(t).accepts();
    // input asset is not compared to the nominal asset (no change)
    let mut t = cancel_tx(false);
    t.inputs[0].asset = [0x77; 32];
    spend("Right(Right((false, 10, 1000)))").tx(t).accepts();
    // burn with data payload still a burn
    let mut t = cancel_tx(true);
    t.outputs[1].script = vec![0x6a, 0x01, 0xaa];
    spend(CANCEL_CHANGE).tx(t).accepts();
}

#[test]
fn cancellation_rejections() {
    let _ = CANCEL_FULL;
    // ratio
    spend("Right(Right((true, 5, 499)))").tx(cancel_tx(true)).rejects();
    spend("Right(Right((true, 6, 500)))").tx(cancel_tx(true)).rejects();
    // overdraw: borrow
    spend("Right(Right((true, 20, 2000)))").tx(cancel_tx(true)).rejects();
    // change output wrong
    let mut t = cancel_tx(true);
    t.outputs[0].amount = 499;
    spend(CANCEL_CHANGE).tx(t).rejects();
    let mut t = cancel_tx(true);
    t.outputs[0].script = vec![0x53];
    spend(CANCEL_CHANGE).tx(t).rejects();
    let mut t = cancel_tx(true);
    t.outputs[0].asset = [SETT; 32];
    spend(CANCEL_CHANGE).tx(t).rejects();
    // burns
    let mut t = cancel_tx(true);
    t.outputs[1].script = vec![0x51];
    spend(CANCEL_CHANGE).tx(t).rejects();
    let mut t = cancel_tx(true);
    t.outputs[2].amount = 4;
    spend(CANCEL_CHANGE).tx(t).rejects();
    let mut t = cancel_tx(true);
    t.outputs[1].asset = [GRA; 32];
    spend(CANCEL_CHANGE).tx(t).rejects();
    // no-change: partial withdrawal
    spend("Right(Right((false, 5, 500)))").tx(cancel_tx(false)).rejects();
    // not at input 0
    let mut t = cancel_tx(true);
    t.inputs.insert(0, inp(1, 5, 0x51));
    t.index = 1;
    spend(CANCEL_CHANGE).tx(t).rejects();
}

// ---------- Exercise ----------
const EX_CHANGE: &str = "Left(Right(Left((true, 5, 500, 250))))";

fn ex_tx(change: bool) -> Tx {
    if change {
        Tx {
            locktime: ST,
            inputs: vec![inp(COLL, 1000, 0x51)],
            outputs: vec![out(COLL, 500, 0x51), out(OPT, 5, BURN), out(SETT, 250, 0x51), Output::fee(1_000)],
            ..Default::default()
        }
    } else {
        Tx {
            locktime: ST,
            inputs: vec![inp(COLL, 500, 0x51)],
            outputs: vec![out(OPT, 5, BURN), out(SETT, 250, 0x51), Output::fee(1_000)],
            ..Default::default()
        }
    }
}

#[test]
fn exercise_accepts() {
    spend(EX_CHANGE).tx(ex_tx(true)).accepts();
    spend("Left(Right(Left((false, 5, 500, 250))))").tx(ex_tx(false)).accepts();
    // later lock time is fine; no upper expiry
    spend(EX_CHANGE).tx(Tx { locktime: ET, ..ex_tx(true) }).accepts();
    // zero everything
    let mut t = ex_tx(false);
    t.inputs[0].amount = 0;
    t.outputs[0].amount = 0;
    t.outputs[1].amount = 0;
    spend("Left(Right(Left((false, 0, 0, 0))))").tx(t).accepts();
}

#[test]
fn exercise_rejections() {
    // lock time
    spend(EX_CHANGE).tx(Tx { locktime: ST - 1, ..ex_tx(true) }).rejects();
    // final sequence -> effective lock zero
    let mut t = ex_tx(true);
    t.inputs[0].sequence = 0xffff_ffff;
    spend(EX_CHANGE).tx(t).rejects();
    // block-height lock does not satisfy a time-valued START
    spend(EX_CHANGE).tx(Tx { locktime: 1000, ..ex_tx(true) }).rejects();
    // ratios
    spend("Left(Right(Left((true, 5, 500, 251))))").tx(ex_tx(true)).rejects();
    spend("Left(Right(Left((true, 5, 501, 250))))").tx(ex_tx(true)).rejects();
    // option burn
    let mut t = ex_tx(true);
    t.outputs[1].script = vec![0x51];
    spend(EX_CHANGE).tx(t).rejects();
    let mut t = ex_tx(true);
    t.outputs[1].amount = 4;
    spend(EX_CHANGE).tx(t).rejects();
    // settlement payout
    let mut t = ex_tx(true);
    t.outputs[2].script = vec![0x53];
    spend(EX_CHANGE).tx(t).rejects();
    let mut t = ex_tx(true);
    t.outputs[2].asset = [COLL; 32];
    spend(EX_CHANGE).tx(t).rejects();
    let mut t = ex_tx(true);
    t.outputs[2].amount = 249;
    spend(EX_CHANGE).tx(t).rejects();
    // change output
    let mut t = ex_tx(true);
    t.outputs[0].amount = 501;
    spend(EX_CHANGE).tx(t).rejects();
    // no change: input must equal withdrawal
    spend("Left(Right(Left((false, 5, 500, 250))))").tx(ex_tx(true)).rejects();
}

// ---------- Settlement claim ----------
fn st_tx(change: bool) -> Tx {
    if change {
        Tx {
            locktime: ST,
            inputs: vec![inp(SETT, 1000, 0x51)],
            outputs: vec![out(SETT, 750, 0x51), out(GRA, 5, BURN), Output::fee(1_000)],
            ..Default::default()
        }
    } else {
        Tx {
            locktime: ST,
            inputs: vec![inp(SETT, 250, 0x51)],
            outputs: vec![out(GRA, 5, BURN), Output::fee(1_000)],
            ..Default::default()
        }
    }
}

#[test]
fn settlement_accepts() {
    spend("Left(Right(Right((true, 5, 250))))").tx(st_tx(true)).accepts();
    spend("Left(Right(Right((false, 5, 250))))").tx(st_tx(false)).accepts();
    spend("Left(Right(Right((true, 5, 250))))").tx(Tx { locktime: 3_000_000_000, ..st_tx(true) }).accepts();
}

#[test]
fn settlement_rejections() {
    let w = "Left(Right(Right((true, 5, 250))))";
    spend(w).tx(Tx { locktime: ST - 1, ..st_tx(true) }).rejects();
    // a height-valued lock time never satisfies a time check
    spend(w).tx(Tx { locktime: 1000, ..st_tx(true) }).rejects();
    spend("Left(Right(Right((true, 5, 249))))").tx(st_tx(true)).rejects();
    spend("Left(Right(Right((true, 4, 250))))").tx(st_tx(true)).rejects();
    let mut t = st_tx(true);
    t.outputs[0].asset = [COLL; 32]; // change must carry settlement asset
    spend(w).tx(t).rejects();
    let mut t = st_tx(true);
    t.outputs[0].amount = 749;
    spend(w).tx(t).rejects();
    let mut t = st_tx(true);
    t.outputs[1].asset = [OPT; 32];
    spend(w).tx(t).rejects();
    let mut t = st_tx(true);
    t.outputs[1].script = vec![0x51];
    spend(w).tx(t).rejects();
    spend("Left(Right(Right((false, 5, 250))))").tx(st_tx(true)).rejects();
}

// ---------- Expiry ----------
fn ex_expiry_tx(change: bool) -> Tx {
    if change {
        Tx {
            locktime: ET,
            inputs: vec![inp(COLL, 1000, 0x51)],
            outputs: vec![out(COLL, 500, 0x51), out(GRA, 5, BURN), Output::fee(1_000)],
            ..Default::default()
        }
    } else {
        Tx {
            locktime: ET,
            inputs: vec![inp(COLL, 500, 0x51)],
            outputs: vec![out(GRA, 5, BURN), Output::fee(1_000)],
            ..Default::default()
        }
    }
}

#[test]
fn expiry_accepts() {
    spend("Right(Left((true, 5, 500)))").tx(ex_expiry_tx(true)).accepts();
    spend("Right(Left((false, 5, 500)))").tx(ex_expiry_tx(false)).accepts();
}

#[test]
fn expiry_rejections() {
    let w = "Right(Left((true, 5, 500)))";
    spend(w).tx(Tx { locktime: ET - 1, ..ex_expiry_tx(true) }).rejects();
    // start-time lock is not enough
    spend(w).tx(Tx { locktime: ST, ..ex_expiry_tx(true) }).rejects();
    spend("Right(Left((true, 5, 400)))").tx(ex_expiry_tx(true)).rejects();
    let mut t = ex_expiry_tx(true);
    t.outputs[1].script = vec![0x51];
    spend(w).tx(t).rejects();
    let mut t = ex_expiry_tx(true);
    t.outputs[0].amount = 499;
    spend(w).tx(t).rejects();
    spend("Right(Left((false, 5, 500)))").tx(ex_expiry_tx(true)).rejects();
}

#[test]
fn zero_and_division_edge() {
    // n = 0, withdrawal = 0 passes the ratio (0/100 = 0 r 0) but n>0 with 0 does not
    let mut t = ex_expiry_tx(false);
    t.inputs[0].amount = 0;
    t.outputs[0].amount = 0;
    spend("Right(Left((false, 0, 0)))").tx(t.clone()).accepts();
    spend("Right(Left((false, 1, 0)))").tx(t).rejects();
}

#[test]
fn zero_denominator_parameters() {
    // COLLATERAL_PER_CONTRACT = 0: only c = 0, n = 0 passes
    let mut t = ex_expiry_tx(false);
    t.inputs[0].amount = 0;
    t.outputs[0].amount = 0;
    spend("Right(Left((false, 0, 0)))").param("COLLATERAL_PER_CONTRACT", "0").tx(t.clone()).accepts();
    spend("Right(Left((false, 5, 0)))").param("COLLATERAL_PER_CONTRACT", "0").tx(t).rejects();
    let t = ex_expiry_tx(false);
    spend("Right(Left((false, 0, 500)))").param("COLLATERAL_PER_CONTRACT", "0").tx(t).rejects();
}
