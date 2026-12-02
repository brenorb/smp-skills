mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

fn h(b: u8) -> String {
    format!("0x{}", format!("{:02x}", b).repeat(32))
}
fn z() -> String {
    h(0)
}
const COLL: u8 = 0x11;
const SETT: u8 = 0x22;
const OPT: u8 = 0x33;
const GRT: u8 = 0x44;
const OTOK: u8 = 0x55;
const GTOK: u8 = 0x66;

fn base<'a>() -> Spend<'a> {
    base_with(10, 20)
}
fn base_with<'a>(cpc: u64, spc: u64) -> Spend<'a> {
    Spend::new(SOURCE)
        .param("START_TIME", "500001000")
        .param("EXPIRY_TIME", "500002000")
        .param("COLLATERAL_ASSET_ID", &h(COLL))
        .param("SETTLEMENT_ASSET_ID", &h(SETT))
        .param("OPTION_ASSET_ID", &h(OPT))
        .param("GRANTOR_ASSET_ID", &h(GRT))
        .param("OPTION_REISSUANCE_TOKEN_ID", &h(OTOK))
        .param("GRANTOR_REISSUANCE_TOKEN_ID", &h(GTOK))
        .param("COLLATERAL_PER_CONTRACT", &cpc.to_string())
        .param("SETTLEMENT_PER_CONTRACT", &spc.to_string())
}

fn b(x: bool) -> &'static str {
    if x { "true" } else { "false" }
}
fn w_fund(settle: u64) -> String {
    format!("Left(Left(({settle}, {z}, {z}, {z}, {z}, {z}, {z}, {z}, {z})))", z = z())
}
fn w_exercise(ch: bool, n: u64, c: u64, s: u64) -> String {
    format!("Left(Right(Left(({}, {n}, {c}, {s}))))", b(ch))
}
fn w_settle(ch: bool, n: u64, s: u64) -> String {
    format!("Left(Right(Right(({}, {n}, {s}))))", b(ch))
}
fn w_expiry(ch: bool, n: u64, c: u64) -> String {
    format!("Right(Left(({}, {n}, {c})))", b(ch))
}
fn w_cancel(ch: bool, n: u64, c: u64) -> String {
    format!("Right(Right(({}, {n}, {c})))", b(ch))
}

fn id(x: u8) -> [u8; 32] {
    [x; 32]
}
fn out(asset: u8, amount: u64, script: u8) -> Output {
    Output { asset: id(asset), amount, script: vec![script] }
}
fn burn(asset: u8, amount: u64) -> Output {
    Output { asset: id(asset), amount, script: vec![0x6a] }
}
// input 0: 100 units of an arbitrary asset (helper does not compare it), script 0x51
fn cov_input(amount: u64) -> Input {
    Input { asset: id(0x99), amount, script: vec![0x51], ..Default::default() }
}
fn tx(locktime: u32, amount: u64, outputs: Vec<Output>) -> Tx {
    let mut o = outputs;
    o.push(Output::fee(1));
    // test locktimes are offsets above the 500_000_000 time threshold (0 stays 0)
    let locktime = if locktime == 0 { 0 } else { locktime + 500_000_000 };
    Tx { locktime, inputs: vec![cov_input(amount)], outputs: o, ..Default::default() }
}

// ---------------- Cancellation ----------------
#[test]
fn cancel_with_change() {
    // n=3 -> c=30, input 100, change 70
    let t = tx(0, 100, vec![out(COLL, 70, 0x51), burn(OPT, 3), burn(GRT, 3)]);
    base().witness("PATH", &w_cancel(true, 3, 30)).tx(t.clone()).accepts();
    // zero change allowed
    let t0 = tx(0, 30, vec![out(COLL, 0, 0x51), burn(OPT, 3), burn(GRT, 3)]);
    base().witness("PATH", &w_cancel(true, 3, 30)).tx(t0).accepts();
    // no time condition, and extra outputs unconstrained
    let mut t2 = t.clone();
    t2.locktime = 5;
    t2.outputs.insert(3, out(7, 5, 0x77));
    base().witness("PATH", &w_cancel(true, 3, 30)).tx(t2).accepts();
}
#[test]
fn cancel_without_change() {
    let t = tx(0, 30, vec![burn(OPT, 3), burn(GRT, 3)]);
    base().witness("PATH", &w_cancel(false, 3, 30)).tx(t).accepts();
    // withdrawn must equal the input amount
    let t = tx(0, 31, vec![burn(OPT, 3), burn(GRT, 3)]);
    base().witness("PATH", &w_cancel(false, 3, 30)).tx(t).rejects();
}
#[test]
fn cancel_rejections() {
    let w = w_cancel(true, 3, 30);
    let good = vec![out(COLL, 70, 0x51), burn(OPT, 3), burn(GRT, 3)];
    base().witness("PATH", &w).tx(tx(0, 100, good.clone())).accepts();
    // wrong change amount, asset, script
    let mut g = good.clone(); g[0] = out(COLL, 69, 0x51);
    base().witness("PATH", &w).tx(tx(0, 100, g)).rejects();
    let mut g = good.clone(); g[0] = out(SETT, 70, 0x51);
    base().witness("PATH", &w).tx(tx(0, 100, g)).rejects();
    let mut g = good.clone(); g[0] = out(COLL, 70, 0x52);
    base().witness("PATH", &w).tx(tx(0, 100, g)).rejects();
    // burn amount / asset / non-burn script
    let mut g = good.clone(); g[1] = burn(OPT, 2);
    base().witness("PATH", &w).tx(tx(0, 100, g)).rejects();
    let mut g = good.clone(); g[2] = burn(OPT, 3);
    base().witness("PATH", &w).tx(tx(0, 100, g)).rejects();
    let mut g = good.clone(); g[2] = out(GRT, 3, 0x51);
    let r = base().witness("PATH", &w).tx(tx(0, 100, g)).run();
    println!("non-OP_RETURN output at burn position: {:?}", r.as_ref().err());
    // ratio mismatch
    base().witness("PATH", &w_cancel(true, 4, 30)).tx(tx(0, 100, good.clone())).rejects();
    // overdraw (borrow)
    base().witness("PATH", &w_cancel(true, 3, 30)).tx(tx(0, 20, good.clone())).rejects();
    // not executing at input 0
    let mut t = tx(0, 100, good.clone());
    t.inputs.push(Input::default());
    t.index = 1;
    base().witness("PATH", &w).tx(t).rejects();
}

// ratio relation with zero denominator
#[test]
fn zero_denominator_ratio() {
    let t = tx(0, 0, vec![out(COLL, 0, 0x51), burn(OPT, 0), burn(GRT, 0)]);
    base_with(0, 20).witness("PATH", &w_cancel(true, 0, 0)).tx(t.clone()).accepts();
    let t1 = tx(0, 5, vec![out(COLL, 0, 0x51), burn(OPT, 0), burn(GRT, 0)]);
    base_with(0, 20).witness("PATH", &w_cancel(true, 0, 5)).tx(t1).rejects();
    // positive quantity not required: n=0,c=0 with positive ratio passes
    base().witness("PATH", &w_cancel(true, 0, 0)).tx(t).accepts();
}

// ---------------- Exercise ----------------
fn ex_outs() -> Vec<Output> {
    // n=3 c=30 s=60; with change: out0 change, out1 burn option, out2 settlement at input0 script
    vec![out(COLL, 70, 0x51), burn(OPT, 3), out(SETT, 60, 0x51)]
}
#[test]
fn exercise_paths() {
    let w = w_exercise(true, 3, 30, 60);
    base().witness("PATH", &w).tx(tx(1000, 100, ex_outs())).accepts();
    // no upper expiry
    base().witness("PATH", &w).tx(tx(3000, 100, ex_outs())).accepts();
    // below start
    base().witness("PATH", &w).tx(tx(999, 100, ex_outs())).rejects();
    base().witness("PATH", &w).tx(tx(0, 100, ex_outs())).rejects();
    // final sequence disables the effective lock
    let mut t = tx(1000, 100, ex_outs());
    t.inputs[0].sequence = 0xffff_ffff;
    base().witness("PATH", &w).tx(t).rejects();
    // a height-style locktime (below 500000000) never satisfies a time check
    let mut t = tx(0, 100, ex_outs());
    t.locktime = 600_000;
    base().witness("PATH", &w).tx(t.clone()).rejects();
    t.locktime = 499_999_999;
    base().witness("PATH", &w).tx(t).rejects();
    // no change
    let nc = vec![burn(OPT, 3), out(SETT, 60, 0x51)];
    base().witness("PATH", &w_exercise(false, 3, 30, 60)).tx(tx(1000, 30, nc.clone())).accepts();
    base().witness("PATH", &w_exercise(false, 3, 30, 60)).tx(tx(1000, 31, nc)).rejects();
}
#[test]
fn exercise_rejections() {
    let w = w_exercise(true, 3, 30, 60);
    let mut o = ex_outs(); o[2] = out(SETT, 59, 0x51);
    base().witness("PATH", &w).tx(tx(1000, 100, o)).rejects();
    let mut o = ex_outs(); o[2] = out(SETT, 60, 0x52);
    base().witness("PATH", &w).tx(tx(1000, 100, o)).rejects();
    let mut o = ex_outs(); o[2] = out(COLL, 60, 0x51);
    base().witness("PATH", &w).tx(tx(1000, 100, o)).rejects();
    let mut o = ex_outs(); o[1] = burn(OPT, 4);
    base().witness("PATH", &w).tx(tx(1000, 100, o)).rejects();
    let mut o = ex_outs(); o[1] = burn(GRT, 3);
    base().witness("PATH", &w).tx(tx(1000, 100, o)).rejects();
    base().witness("PATH", &w_exercise(true, 3, 30, 61)).tx(tx(1000, 100, ex_outs())).rejects();
    base().witness("PATH", &w_exercise(true, 3, 31, 60)).tx(tx(1000, 100, ex_outs())).rejects();
    // short transaction: missing output 2
    let o = vec![out(COLL, 70, 0x51), burn(OPT, 3)];
    base().witness("PATH", &w).tx(tx(1000, 100, o)).rejects();
}

// ---------------- Settlement ----------------
#[test]
fn settlement_paths() {
    let o = vec![out(SETT, 40, 0x51), burn(GRT, 3)];
    let w = w_settle(true, 3, 60);
    base().witness("PATH", &w).tx(tx(1000, 100, o.clone())).accepts();
    base().witness("PATH", &w).tx(tx(5000, 100, o.clone())).accepts();
    base().witness("PATH", &w).tx(tx(999, 100, o.clone())).rejects();
    // change asset must be the settlement asset
    let bad = vec![out(COLL, 40, 0x51), burn(GRT, 3)];
    base().witness("PATH", &w).tx(tx(1000, 100, bad)).rejects();
    // wrong burn asset / amount
    let bad = vec![out(SETT, 40, 0x51), burn(OPT, 3)];
    base().witness("PATH", &w).tx(tx(1000, 100, bad)).rejects();
    let bad = vec![out(SETT, 40, 0x51), burn(GRT, 2)];
    base().witness("PATH", &w).tx(tx(1000, 100, bad)).rejects();
    // ratio
    base().witness("PATH", &w_settle(true, 3, 61)).tx(tx(1000, 100, o)).rejects();
    // no change
    let nc = vec![burn(GRT, 3)];
    base().witness("PATH", &w_settle(false, 3, 60)).tx(tx(1000, 60, nc.clone())).accepts();
    base().witness("PATH", &w_settle(false, 3, 60)).tx(tx(1000, 61, nc.clone())).rejects();
    base().witness("PATH", &w_settle(false, 3, 60)).tx(tx(999, 60, nc)).rejects();
}

// ---------------- Expiry ----------------
#[test]
fn expiry_paths() {
    let o = vec![out(COLL, 70, 0x51), burn(GRT, 3)];
    let w = w_expiry(true, 3, 30);
    base().witness("PATH", &w).tx(tx(2000, 100, o.clone())).accepts();
    base().witness("PATH", &w).tx(tx(9000, 100, o.clone())).accepts();
    base().witness("PATH", &w).tx(tx(1999, 100, o.clone())).rejects();
    // START is not enough
    base().witness("PATH", &w).tx(tx(1000, 100, o.clone())).rejects();
    let bad = vec![out(COLL, 70, 0x51), burn(OPT, 3)];
    base().witness("PATH", &w).tx(tx(2000, 100, bad)).rejects();
    base().witness("PATH", &w_expiry(true, 3, 31)).tx(tx(2000, 100, o)).rejects();
    let nc = vec![burn(GRT, 3)];
    base().witness("PATH", &w_expiry(false, 3, 30)).tx(tx(2000, 30, nc.clone())).accepts();
    base().witness("PATH", &w_expiry(false, 3, 30)).tx(tx(2000, 29, nc)).rejects();
}

// ---------------- Funding ----------------
fn fund_tx() -> Tx {
    let tok = |a: u8| Input { asset: id(a), amount: 1, script: vec![0x51], issuance: Some(3), ..Default::default() };
    let mut i1 = tok(GTOK);
    i1.txid = [0x0b; 32];
    Tx {
        inputs: vec![tok(OTOK), i1],
        outputs: vec![
            out(OTOK, 1, 0x51),
            out(GTOK, 1, 0x51),
            out(COLL, 30, 0x51),
            out(OPT, 3, 0xa1),
            out(GRT, 3, 0xa2),
            Output::fee(1),
        ],
        ..Default::default()
    }
}
#[test]
fn funding_accepts() {
    base().witness("PATH", &w_fund(60)).tx(fund_tx()).accepts();
    // executing input 1 is also fine
    let mut t = fund_tx(); t.index = 1;
    base().witness("PATH", &w_fund(60)).tx(t).accepts();
    // no time lock, no signature, extra inputs/outputs ok
    let mut t = fund_tx();
    t.locktime = 12345;
    t.outputs.push(out(5, 5, 0x55));
    base().witness("PATH", &w_fund(60)).tx(t).accepts();
}
#[test]
fn funding_rejections() {
    let w = w_fund(60);
    let r = |t: Tx| base().witness("PATH", &w).tx(t).rejects();
    // executing input 2
    let mut t = fund_tx(); t.inputs.push(Input::default()); t.index = 2; r(t);
    // settlement witness ratio
    base().witness("PATH", &w_fund(61)).tx(fund_tx()).rejects();
    // collateral ratio
    let mut t = fund_tx(); t.outputs[2] = out(COLL, 31, 0x51); r(t);
    let mut t = fund_tx(); t.outputs[2] = out(SETT, 30, 0x51); r(t);
    // scripts
    let mut t = fund_tx(); t.outputs[2] = out(COLL, 30, 0x52); r(t);
    let mut t = fund_tx(); t.outputs[0] = out(OTOK, 1, 0x52); r(t);
    let mut t = fund_tx(); t.outputs[1] = out(GTOK, 1, 0x52); r(t);
    let mut t = fund_tx(); t.inputs[1].script = vec![0x52]; r(t);
    // token identities / quantities
    let mut t = fund_tx(); t.inputs[0].asset = id(GTOK); r(t);
    let mut t = fund_tx(); t.inputs[1].asset = id(OTOK); r(t);
    let mut t = fund_tx(); t.outputs[0] = out(GTOK, 1, 0x51); r(t);
    let mut t = fund_tx(); t.outputs[1] = out(GTOK, 2, 0x51); r(t);
    let mut t = fund_tx(); t.inputs[0].amount = 2; r(t);
    // issuance amounts
    let mut t = fund_tx(); t.inputs[1].issuance = Some(4); r(t);
    let mut t = fund_tx(); t.inputs[0].issuance = None; r(t);
    let mut t = fund_tx(); t.inputs[1].issuance = None; r(t);
    // option / grantor outputs
    let mut t = fund_tx(); t.outputs[3] = out(OPT, 2, 0xa1); r(t);
    let mut t = fund_tx(); t.outputs[3] = out(GRT, 3, 0xa1); r(t);
    let mut t = fund_tx(); t.outputs[4] = out(GRT, 4, 0xa2); r(t);
    let mut t = fund_tx(); t.outputs[4] = out(OPT, 3, 0xa2); r(t);
    // missing output 4
    let mut t = fund_tx(); t.outputs.remove(4); r(t);
}
