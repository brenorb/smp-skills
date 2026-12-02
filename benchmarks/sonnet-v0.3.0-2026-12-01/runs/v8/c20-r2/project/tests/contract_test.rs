mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

const COL: u8 = 0xc1;
const PRE: u8 = 0xc2;
const SET: u8 = 0xc3;
const OTHER: u8 = 0xee;
const S: [u8; 1] = [0x51];
const R: [u8; 1] = [0x77];

fn h(b: u8) -> String {
    format!("0x{}", hex::encode([b; 32]))
}

fn base<'a>(sel: &str) -> Spend<'a> {
    Spend::new(include_str!("../simf/contract.simf"))
        .param("COLLATERAL_ASSET_ID", &h(COL))
        .param("PREMIUM_ASSET_ID", &h(PRE))
        .param("SETTLEMENT_ASSET_ID", &h(SET))
        .param("COLLATERAL_PER_CONTRACT", "10")
        .param("PREMIUM_PER_COLLATERAL", "3")
        .param("EXPIRY_TIME", "600000000")
        .param("USER_PUBKEY", "@PK1")
        .witness("SELECTOR", sel)
        .witness("USER_SIGHASH_ALL", "@SIG1")
}

fn inp(script: &[u8], amount: u64) -> Input {
    Input { script: script.to_vec(), amount, ..Default::default() }
}
fn out(asset: u8, amount: u64, script: &[u8]) -> Output {
    Output { asset: [asset; 32], amount, script: script.to_vec() }
}

// ---------- swap ----------
fn swap_tx(index: usize) -> Tx {
    // c=40, p=120, s=400; reserves 100 / 300
    Tx {
        inputs: vec![inp(&S, 100), inp(&S, 300)],
        outputs: vec![
            out(COL, 60, &S),
            out(PRE, 180, &S),
            out(SET, 400, &S),
            out(COL, 40, &R),
            out(PRE, 120, &R),
            Output::fee(1000),
        ],
        index,
        ..Default::default()
    }
}
fn swap_tx_mod(f: impl Fn(&mut Tx)) -> Tx {
    let mut t = swap_tx(0);
    f(&mut t);
    t
}
const SW: &str = "Left((40, true))";

#[test]
fn swap_with_change_accepts_both_indices_and_no_sig() {
    base(SW).witness("USER_SIGHASH_ALL", "@INVALID").tx(swap_tx(0)).accepts();
    base(SW).witness("USER_SIGHASH_ALL", "@INVALID").tx(swap_tx(1)).accepts();
}

#[test]
fn swap_ignores_time_and_input_assets() {
    let mut t = swap_tx(0);
    t.locktime = 5_000_000; // past expiry, nonfinal sequence
    t.inputs[0].asset = [OTHER; 32];
    t.inputs[1].asset = [OTHER; 32];
    base(SW).tx(t).accepts();
}

#[test]
fn swap_rejects_bad_index() {
    let mut t = swap_tx(0);
    t.inputs.push(inp(&S, 1));
    t.index = 2;
    base(SW).tx(t).rejects();
}

#[test]
fn swap_rejects_different_input_scripts() {
    let t = swap_tx_mod(|t| t.inputs[1].script = vec![0x53]);
    base(SW).tx(t).rejects();
}

#[test]
fn swap_zero_change_allowed() {
    let t = Tx {
        inputs: vec![inp(&S, 40), inp(&S, 120)],
        outputs: vec![
            out(COL, 0, &S),
            out(PRE, 0, &S),
            out(SET, 400, &S),
            out(COL, 40, &R),
            out(PRE, 120, &R),
            Output::fee(1000),
        ],
        ..Default::default()
    };
    base(SW).tx(t).accepts();
}

#[test]
fn swap_change_borrow_rejects() {
    // c=40 but only 30 available
    let t = swap_tx_mod(|t| t.inputs[0].amount = 30);
    base(SW).tx(t).rejects();
    // premium short: 100 < 120
    let t = swap_tx_mod(|t| t.inputs[1].amount = 100);
    base(SW).tx(t).rejects();
}

#[test]
fn swap_change_output_checks() {
    base(SW).tx(swap_tx_mod(|t| t.outputs[0].amount = 59)).rejects();
    base(SW).tx(swap_tx_mod(|t| t.outputs[0].asset = [PRE; 32])).rejects();
    base(SW).tx(swap_tx_mod(|t| t.outputs[0].script = R.to_vec())).rejects();
    base(SW).tx(swap_tx_mod(|t| t.outputs[1].amount = 181)).rejects();
    base(SW).tx(swap_tx_mod(|t| t.outputs[1].asset = [COL; 32])).rejects();
    base(SW).tx(swap_tx_mod(|t| t.outputs[1].script = R.to_vec())).rejects();
}

#[test]
fn swap_settlement_checks() {
    base(SW).tx(swap_tx_mod(|t| t.outputs[2].amount = 410)).rejects(); // remainder
    base(SW).tx(swap_tx_mod(|t| t.outputs[2].amount = 390)).rejects();
    base(SW).tx(swap_tx_mod(|t| t.outputs[2].asset = [COL; 32])).rejects();
    base(SW).tx(swap_tx_mod(|t| t.outputs[2].script = R.to_vec())).rejects();
    // 409 -> (40, 9): rejected by remainder rule
    base(SW).tx(swap_tx_mod(|t| t.outputs[2].amount = 409)).rejects();
}

#[test]
fn swap_recipient_checks() {
    base(SW).tx(swap_tx_mod(|t| t.outputs[3].amount = 39)).rejects();
    base(SW).tx(swap_tx_mod(|t| t.outputs[3].asset = [PRE; 32])).rejects();
    base(SW).tx(swap_tx_mod(|t| t.outputs[4].amount = 119)).rejects();
    base(SW).tx(swap_tx_mod(|t| t.outputs[4].asset = [COL; 32])).rejects();
    // recipient scripts are unconstrained
    base(SW).tx(swap_tx_mod(|t| { t.outputs[3].script = vec![0x99]; t.outputs[4].script = vec![0x98]; })).accepts();
}

#[test]
fn swap_missing_outputs_reject() {
    base(SW).tx(swap_tx_mod(|t| { t.outputs.truncate(4); })).rejects();
}

#[test]
fn swap_without_change() {
    let t = Tx {
        inputs: vec![inp(&S, 40), inp(&S, 120)],
        outputs: vec![out(SET, 400, &S), out(COL, 40, &R), out(PRE, 120, &R), Output::fee(1000)],
        ..Default::default()
    };
    let nc = "Left((40, false))";
    base(nc).tx(t.clone()).accepts();
    let t1 = Tx { index: 1, ..t.clone() };
    base(nc).tx(t1).accepts();
    // c must equal c_available
    let mut a = t.clone();
    a.inputs[0].amount = 41;
    base(nc).tx(a).rejects();
    // p must equal p_available
    let mut b = t.clone();
    b.inputs[1].amount = 121;
    base(nc).tx(b).rejects();
    // settlement/recipient output wrong
    let mut d = t.clone();
    d.outputs[0].amount = 399;
    base(nc).tx(d).rejects();
    let mut e = t.clone();
    e.outputs[2].amount = 119;
    base(nc).tx(e).rejects();
    // the change-style layout is not accepted without change flag
    base(nc).tx(swap_tx(0)).rejects();
}

#[test]
fn swap_product_overflow_rejects() {
    // c * 3 overflows u64 -> high limb nonzero
    let c = (u64::MAX / 3 + 1).to_string();
    let sel = format!("Left(({}, false))", c);
    let t = Tx {
        inputs: vec![inp(&S, 1), inp(&S, 1)],
        outputs: vec![out(SET, 1, &S), out(COL, 1, &R), out(PRE, 1, &R), Output::fee(1000)],
        ..Default::default()
    };
    base(&sel).tx(t).rejects();
}

#[test]
fn swap_zero_multiplier() {
    // div_mod_64(s, 0) = (0, s) => requires c=0 and s=0
    let t = Tx {
        inputs: vec![inp(&S, 0), inp(&S, 0)],
        outputs: vec![out(SET, 0, &S), out(COL, 0, &R), out(PRE, 0, &R), Output::fee(1000)],
        ..Default::default()
    };
    base("Left((0, false))").param("COLLATERAL_PER_CONTRACT", "0").tx(t.clone()).accepts();
    let mut t2 = t.clone();
    t2.outputs[0].amount = 5;
    base("Left((0, false))").param("COLLATERAL_PER_CONTRACT", "0").tx(t2).rejects();
    // c != 0 can never satisfy it
    let t3 = Tx {
        inputs: vec![inp(&S, 4), inp(&S, 12)],
        outputs: vec![out(SET, 0, &S), out(COL, 4, &R), out(PRE, 12, &R), Output::fee(1000)],
        ..Default::default()
    };
    base("Left((4, false))").param("COLLATERAL_PER_CONTRACT", "0").tx(t3).rejects();
}

#[test]
fn swap_zero_premium_rate() {
    let t = Tx {
        inputs: vec![inp(&S, 4), inp(&S, 7)],
        outputs: vec![out(SET, 40, &S), out(COL, 4, &R), out(PRE, 0, &R), Output::fee(1000)],
        ..Default::default()
    };
    // p = 0 but p_available = 7 -> no-change requires equality
    base("Left((4, false))").param("PREMIUM_PER_COLLATERAL", "0").tx(t).rejects();
    let t = Tx {
        inputs: vec![inp(&S, 4), inp(&S, 7)],
        outputs: vec![out(COL, 0, &S), out(PRE, 7, &S), out(SET, 40, &S), out(COL, 4, &R), out(PRE, 0, &R), Output::fee(1000)],
        ..Default::default()
    };
    base("Left((4, true))").param("PREMIUM_PER_COLLATERAL", "0").tx(t).accepts();
}

// ---------- withdraw ----------
fn withdraw_tx() -> Tx {
    Tx {
        inputs: vec![inp(&S, 777)],
        outputs: vec![out(SET, 777, &R), Output::fee(1000)],
        ..Default::default()
    }
}
fn wd_input_asset(t: &mut Tx, a: u8) {
    t.inputs[0].asset = [a; 32];
}
const WD: &str = "Right(Left(()))";

#[test]
fn withdraw_accepts() {
    let mut t = withdraw_tx();
    wd_input_asset(&mut t, SET);
    base(WD).tx(t.clone()).accepts();
    // any locktime, extra inputs/outputs are fine
    let mut t2 = t.clone();
    t2.locktime = 3;
    t2.inputs.push(inp(&R, 5));
    t2.outputs.push(out(COL, 9, &R));
    base(WD).tx(t2).accepts();
}

#[test]
fn withdraw_rejections() {
    let mut t = withdraw_tx();
    wd_input_asset(&mut t, SET);
    base(WD).witness("USER_SIGHASH_ALL", "@SIG2").tx(t.clone()).rejects();
    base(WD).witness("USER_SIGHASH_ALL", "@INVALID").tx(t.clone()).rejects();
    // signature commits to the outputs
    let mut changed = t.clone();
    changed.outputs[0].script = vec![0x88];
    base(WD).signed_tx(t.clone()).tx(changed).rejects();
    // wrong input asset
    let mut a = t.clone();
    a.inputs[0].asset = [COL; 32];
    base(WD).tx(a).rejects();
    // output amount / asset / missing
    let mut b = t.clone();
    b.outputs[0].amount = 776;
    base(WD).tx(b).rejects();
    let mut c = t.clone();
    c.outputs[0].asset = [PRE; 32];
    base(WD).tx(c).rejects();
    // current index not 0
    let mut d = t.clone();
    d.inputs.push(inp(&S, 777));
    d.inputs[1].asset = [SET; 32];
    d.index = 1;
    base(WD).tx(d).rejects();
    // missing output 0
    let mut e = t.clone();
    e.outputs.clear();
    base(WD).tx(e).rejects();
}

// ---------- reclaim ----------
const RC: &str = "Right(Right(()))";
fn reclaim_tx(index: usize) -> Tx {
    let mut a = inp(&S, 50);
    a.asset = [COL; 32];
    let mut b = inp(&S, 150);
    b.asset = [PRE; 32];
    Tx {
        locktime: 600_000_000,
        inputs: vec![
            Input { sequence: 0xfffffffe, ..a },
            Input { sequence: 0xfffffffe, ..b },
        ],
        outputs: vec![out(COL, 50, &R), out(PRE, 150, &R), Output::fee(1000)],
        index,
        ..Default::default()
    }
}

#[test]
fn reclaim_accepts() {
    base(RC).tx(reclaim_tx(0)).accepts();
    base(RC).tx(reclaim_tx(1)).accepts();
    let mut t = reclaim_tx(0);
    t.locktime = 700_000_000;
    base(RC).tx(t).accepts();
}

#[test]
fn reclaim_rejections() {
    let mut t = reclaim_tx(0);
    t.locktime = 599_999_999;
    base(RC).tx(t).rejects();
    // final sequences => effective lock zero
    let mut t = reclaim_tx(0);
    t.inputs[0].sequence = 0xffffffff;
    t.inputs[1].sequence = 0xffffffff;
    base(RC).tx(t).rejects();
    // a height-type lock (< 500000000) is effective time zero
    let mut t = reclaim_tx(0);
    t.locktime = 400_000_000;
    base(RC).tx(t).rejects();
    // zero expiry never needs a lock, even with final sequences
    let mut t = reclaim_tx(0);
    t.locktime = 0;
    t.inputs[0].sequence = 0xffffffff;
    t.inputs[1].sequence = 0xffffffff;
    base(RC).param("EXPIRY_TIME", "0").tx(t).accepts();
    // bad signatures
    base(RC).witness("USER_SIGHASH_ALL", "@SIG2").tx(reclaim_tx(0)).rejects();
    base(RC).witness("USER_SIGHASH_ALL", "@INVALID").tx(reclaim_tx(0)).rejects();
    // different scripts
    let mut t = reclaim_tx(0);
    t.inputs[1].script = vec![0x53];
    base(RC).tx(t).rejects();
    // wrong input assets
    let mut t = reclaim_tx(0);
    t.inputs[0].asset = [PRE; 32];
    base(RC).tx(t).rejects();
    let mut t = reclaim_tx(0);
    t.inputs[1].asset = [COL; 32];
    base(RC).tx(t).rejects();
    // outputs
    let mut t = reclaim_tx(0);
    t.outputs[0].amount = 49;
    base(RC).tx(t).rejects();
    let mut t = reclaim_tx(0);
    t.outputs[1].asset = [SET; 32];
    base(RC).tx(t).rejects();
    let mut t = reclaim_tx(0);
    t.outputs[1].amount = 149;
    base(RC).tx(t).rejects();
    // index 2
    let mut t = reclaim_tx(0);
    t.inputs.push(inp(&S, 1));
    t.index = 2;
    base(RC).tx(t).rejects();
    // signature commits to inputs
    let mut more = reclaim_tx(0);
    more.inputs.push(Input { txid: [9; 32], ..Default::default() });
    base(RC).signed_tx(reclaim_tx(0)).tx(more).rejects();
}

#[test]
fn signature_is_read_but_unused_for_swap() {
    // swap accepts a garbage signature (checked above) and the unused const sanity
    let _ = SOURCE;
}
