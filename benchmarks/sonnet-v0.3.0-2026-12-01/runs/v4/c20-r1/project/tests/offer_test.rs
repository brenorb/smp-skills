mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
const COL: [u8; 32] = [0x01; 32];
const PREM: [u8; 32] = [0x02; 32];
const SET: [u8; 32] = [0x03; 32];
const OTHER: [u8; 32] = [0x09; 32];
const EXPIRY: u32 = 600_000_000;

fn lit(a: [u8; 32]) -> String {
    format!("0x{}", hex::encode(a))
}

fn base<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
        .param("COLLATERAL_ASSET", &lit(COL))
        .param("PREMIUM_ASSET", &lit(PREM))
        .param("SETTLEMENT_ASSET", &lit(SET))
        .param("COLLATERAL_PER_CONTRACT", "5")
        .param("PREMIUM_PER_COLLATERAL", "3")
        .param("EXPIRY_TIME", &EXPIRY.to_string())
        .param("USER_PUBKEY", "@PK1")
        .witness("USER_SIGHASH_ALL", "@INVALID")
}

fn inp(asset: [u8; 32], amount: u64) -> Input {
    Input { asset, amount, ..Default::default() }
}
fn out(asset: [u8; 32], amount: u64, script: u8) -> Output {
    Output { asset, amount, script: vec![script] }
}

// ---------------- swap ----------------
// c=10, p=30, s=50; reserves 100 collateral / 500 premium.
fn swap_tx_change(index: usize) -> Tx {
    Tx {
        inputs: vec![inp(COL, 100), inp(PREM, 500)],
        outputs: vec![
            out(COL, 90, 0x51),
            out(PREM, 470, 0x51),
            out(SET, 50, 0x51),
            out(COL, 10, 0x52),
            out(PREM, 30, 0x53),
            Output::fee(1000),
        ],
        index,
        ..Default::default()
    }
}
fn swap_tx_full(index: usize) -> Tx {
    Tx {
        inputs: vec![inp(COL, 10), inp(PREM, 30)],
        outputs: vec![out(SET, 50, 0x51), out(COL, 10, 0x52), out(PREM, 30, 0x53)],
        index,
        ..Default::default()
    }
}
fn swap(sel: &str) -> Spend<'static> {
    base().witness("SELECTOR", sel)
}

#[test]
fn swap_with_change_accepts_both_indices() {
    swap("Left((10, true))").tx(swap_tx_change(0)).accepts();
    swap("Left((10, true))").tx(swap_tx_change(1)).accepts();
}

#[test]
fn swap_without_change_accepts() {
    swap("Left((10, false))").tx(swap_tx_full(0)).accepts();
    swap("Left((10, false))").tx(swap_tx_full(1)).accepts();
}

#[test]
fn swap_zero_change_and_ignores_input_assets_and_after_expiry() {
    let mut t = swap_tx_change(0);
    t.inputs = vec![inp(COL, 10), inp(PREM, 30)];
    t.outputs[0] = out(COL, 0, 0x51);
    t.outputs[1] = out(PREM, 0, 0x51);
    t.locktime = EXPIRY + 5;
    swap("Left((10, true))").tx(t.clone()).accepts();
    // input assets are not compared
    t.inputs = vec![inp(OTHER, 10), inp(OTHER, 30)];
    swap("Left((10, true))").tx(t).accepts();
}

#[test]
fn swap_rejections() {
    let s = || swap("Left((10, true))");
    // index 2
    let mut t = swap_tx_change(0);
    t.inputs.push(inp(PREM, 1));
    t.index = 2;
    s().tx(t).rejects();
    // input 1 script differs
    let mut t = swap_tx_change(0);
    t.inputs[1].script = vec![0x77];
    s().tx(t).rejects();
    // wrong change amounts
    let mut t = swap_tx_change(0);
    t.outputs[0].amount = 89;
    s().tx(t).rejects();
    let mut t = swap_tx_change(0);
    t.outputs[1].amount = 471;
    s().tx(t).rejects();
    // wrong change assets
    let mut t = swap_tx_change(0);
    t.outputs[0].asset = OTHER;
    s().tx(t).rejects();
    let mut t = swap_tx_change(0);
    t.outputs[1].asset = OTHER;
    s().tx(t).rejects();
    // wrong change scripts
    let mut t = swap_tx_change(0);
    t.outputs[0].script = vec![0x55];
    s().tx(t).rejects();
    let mut t = swap_tx_change(0);
    t.outputs[1].script = vec![0x55];
    s().tx(t).rejects();
    // settlement wrong script / asset / amount (not multiple / wrong quotient)
    let mut t = swap_tx_change(0);
    t.outputs[2].script = vec![0x55];
    s().tx(t).rejects();
    let mut t = swap_tx_change(0);
    t.outputs[2].asset = OTHER;
    s().tx(t).rejects();
    let mut t = swap_tx_change(0);
    t.outputs[2].amount = 51;
    s().tx(t).rejects();
    let mut t = swap_tx_change(0);
    t.outputs[2].amount = 45;
    s().tx(t).rejects();
    // recipient outputs
    let mut t = swap_tx_change(0);
    t.outputs[3].amount = 9;
    s().tx(t).rejects();
    let mut t = swap_tx_change(0);
    t.outputs[3].asset = OTHER;
    s().tx(t).rejects();
    let mut t = swap_tx_change(0);
    t.outputs[4].amount = 31;
    s().tx(t).rejects();
    let mut t = swap_tx_change(0);
    t.outputs[4].asset = OTHER;
    s().tx(t).rejects();
    // missing output
    let mut t = swap_tx_change(0);
    t.outputs.truncate(4);
    s().tx(t).rejects();
    // exchange more than available (borrow)
    swap("Left((101, true))").tx(swap_tx_change(0)).rejects();
}

#[test]
fn swap_without_change_rejections() {
    let s = || swap("Left((10, false))");
    // partial: c != c_available
    let mut t = swap_tx_full(0);
    t.inputs[0].amount = 11;
    s().tx(t).rejects();
    // p != p_available
    let mut t = swap_tx_full(0);
    t.inputs[1].amount = 31;
    s().tx(t).rejects();
    // change layout used with change=false -> outputs shifted
    s().tx(swap_tx_change(0)).rejects();
    // wrong settlement
    let mut t = swap_tx_full(0);
    t.outputs[0].amount = 55;
    s().tx(t).rejects();
}

#[test]
fn swap_premium_overflow_and_zero_multiplier() {
    // c * rate overflows 64 bits -> high limb nonzero
    let big = "Left((18446744073709551615, true))";
    swap(big).param("PREMIUM_PER_COLLATERAL", "2").tx(swap_tx_change(0)).rejects();
    // zero multiplier: only c=0, s=0 passes
    let t = Tx {
        inputs: vec![inp(COL, 100), inp(PREM, 500)],
        outputs: vec![
            out(COL, 100, 0x51),
            out(PREM, 500, 0x51),
            out(SET, 0, 0x51),
            out(COL, 0, 0x52),
            out(PREM, 0, 0x52),
        ],
        ..Default::default()
    };
    swap("Left((0, true))").param("COLLATERAL_PER_CONTRACT", "0").tx(t.clone()).accepts();
    let mut t2 = t.clone();
    t2.outputs[2].amount = 5;
    swap("Left((0, true))").param("COLLATERAL_PER_CONTRACT", "0").tx(t2).rejects();
    swap("Left((10, true))").param("COLLATERAL_PER_CONTRACT", "0").tx(swap_tx_change(0)).rejects();
}

#[test]
fn swap_needs_explicit_amounts_and_no_signature() {
    // signature witness is invalid in base(); acceptance above shows it is unread.
    let mut t = swap_tx_change(0);
    t.outputs.truncate(2);
    swap("Left((10, true))").tx(t).rejects();
}

// ---------------- withdraw ----------------
fn wd_tx() -> Tx {
    Tx {
        inputs: vec![inp(SET, 77)],
        outputs: vec![out(SET, 77, 0x66), Output::fee(0)],
        ..Default::default()
    }
}
fn wd() -> Spend<'static> {
    base().witness("SELECTOR", "Right(Left(()))").witness("USER_SIGHASH_ALL", "@SIG1")
}

#[test]
fn withdraw_accepts() {
    wd().tx(wd_tx()).accepts();
    // other inputs and lock irrelevant
    let mut t = wd_tx();
    t.inputs.push(inp(OTHER, 5));
    t.locktime = 3;
    wd().tx(t).accepts();
}

#[test]
fn withdraw_rejections() {
    wd().witness("USER_SIGHASH_ALL", "@SIG2").tx(wd_tx()).rejects();
    wd().witness("USER_SIGHASH_ALL", "@INVALID").tx(wd_tx()).rejects();
    // signature must commit to this tx
    let mut t = wd_tx();
    t.outputs[0].script = vec![0x67];
    wd().signed_tx(wd_tx()).tx(t).rejects();
    // current index must be 0
    let mut t = wd_tx();
    t.inputs.insert(0, inp(SET, 77));
    t.index = 1;
    wd().tx(t).rejects();
    // input asset not settlement
    let mut t = wd_tx();
    t.inputs[0].asset = OTHER;
    wd().tx(t).rejects();
    // output wrong amount / asset
    let mut t = wd_tx();
    t.outputs[0].amount = 76;
    wd().tx(t).rejects();
    let mut t = wd_tx();
    t.outputs[0].asset = OTHER;
    wd().tx(t).rejects();
}

// ---------------- reclaim ----------------
fn rc_tx(index: usize) -> Tx {
    Tx {
        inputs: vec![inp(COL, 100), inp(PREM, 500)],
        outputs: vec![out(COL, 100, 0x61), out(PREM, 500, 0x62)],
        locktime: EXPIRY,
        index,
        ..Default::default()
    }
}
fn rc() -> Spend<'static> {
    base().witness("SELECTOR", "Right(Right(()))").witness("USER_SIGHASH_ALL", "@SIG1")
}

#[test]
fn reclaim_accepts_at_boundary_and_both_indices() {
    rc().tx(rc_tx(0)).accepts();
    rc().tx(rc_tx(1)).accepts();
    let mut t = rc_tx(0);
    t.locktime = EXPIRY + 1000;
    rc().tx(t).accepts();
}

#[test]
fn reclaim_rejections() {
    let mut t = rc_tx(0);
    t.locktime = EXPIRY - 1;
    rc().tx(t).rejects();
    // all-final sequences => effective lock zero
    let mut t = rc_tx(0);
    t.inputs[0].sequence = 0xffff_ffff;
    t.inputs[1].sequence = 0xffff_ffff;
    rc().tx(t).rejects();
    // height-type locktime
    let mut t = rc_tx(0);
    t.locktime = 400_000_000;
    rc().tx(t).rejects();
    rc().witness("USER_SIGHASH_ALL", "@SIG2").tx(rc_tx(0)).rejects();
    rc().witness("USER_SIGHASH_ALL", "@INVALID").tx(rc_tx(0)).rejects();
    // index 2
    let mut t = rc_tx(0);
    t.inputs.push(inp(PREM, 1));
    t.index = 2;
    rc().tx(t).rejects();
    // input 1 script differs
    let mut t = rc_tx(0);
    t.inputs[1].script = vec![0x77];
    rc().tx(t).rejects();
    // input assets
    let mut t = rc_tx(0);
    t.inputs[0].asset = OTHER;
    rc().tx(t).rejects();
    let mut t = rc_tx(0);
    t.inputs[1].asset = OTHER;
    rc().tx(t).rejects();
    // outputs
    let mut t = rc_tx(0);
    t.outputs[0].amount = 99;
    rc().tx(t).rejects();
    let mut t = rc_tx(0);
    t.outputs[1].amount = 499;
    rc().tx(t).rejects();
    let mut t = rc_tx(0);
    t.outputs[0].asset = OTHER;
    rc().tx(t).rejects();
    let mut t = rc_tx(0);
    t.outputs[1].asset = COL;
    rc().tx(t).rejects();
    // signature commits to outputs
    let mut t = rc_tx(0);
    t.outputs[0].script = vec![0x63];
    rc().signed_tx(rc_tx(0)).tx(t).rejects();
}
