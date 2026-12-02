mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
const LIB: &str = include_str!("../simf/lib/tx.simf");

const COL: [u8; 32] = [1; 32];
const PRE: [u8; 32] = [2; 32];
const SET: [u8; 32] = [3; 32];
const OTHER: [u8; 32] = [9; 32];
const EXPIRY: u32 = 500_000_100;

fn hex32(b: [u8; 32]) -> String {
    format!("0x{}", hex::encode(b))
}

fn base<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
        .param("COLLATERAL_ASSET_ID", &hex32(COL))
        .param("PREMIUM_ASSET_ID", &hex32(PRE))
        .param("SETTLEMENT_ASSET_ID", &hex32(SET))
        .param("COLLATERAL_PER_CONTRACT", "10")
        .param("PREMIUM_PER_COLLATERAL", "3")
        .param("EXPIRY_TIME", &EXPIRY.to_string())
        .param("USER_PUBKEY", "@PK1")
        .witness("USER_SIGHASH_ALL", "@SIG1")
}

fn inp(asset: [u8; 32], amount: u64, script: u8) -> Input {
    Input { asset, amount, script: vec![script], ..Default::default() }
}
fn out(asset: [u8; 32], amount: u64, script: u8) -> Output {
    Output { asset, amount, script: vec![script] }
}
fn reserves() -> Vec<Input> {
    vec![inp(COL, 100, 0x51), Input { txid: [7; 32], ..inp(PRE, 300, 0x51) }]
}
fn tx(index: usize, inputs: Vec<Input>, outputs: Vec<Output>) -> Tx {
    Tx { index, inputs, outputs, ..Default::default() }
}
fn sel(s: &str) -> Spend<'static> {
    base().witness("PATH", s)
}

// ---------- swap ----------
fn swap_change_outs(c_change: u64, p_change: u64, s: u64, c: u64, p: u64) -> Vec<Output> {
    vec![
        out(COL, c_change, 0x51),
        out(PRE, p_change, 0x51),
        out(SET, s, 0x51),
        out(COL, c, 0xaa),
        out(PRE, p, 0xbb),
    ]
}

#[test]
fn swap_with_change_accepts_at_both_indices() {
    for idx in [0usize, 1] {
        sel("Left((5, true))")
            .tx(tx(idx, reserves(), swap_change_outs(95, 285, 50, 5, 15)))
            .accepts();
    }
}

#[test]
fn swap_with_change_zero_change_and_zero_exchange() {
    sel("Left((100, true))").tx(tx(0, reserves(), swap_change_outs(0, 0, 1000, 100, 300))).accepts();
    // c = 0, s = 0
    sel("Left((0, true))").tx(tx(0, reserves(), swap_change_outs(100, 300, 0, 0, 0))).accepts();
}

#[test]
fn swap_ignores_input_asset_ids_and_needs_no_signature() {
    let ins = vec![inp(OTHER, 100, 0x51), Input { txid: [7; 32], ..inp(OTHER, 300, 0x51) }];
    sel("Left((5, true))")
        .witness("USER_SIGHASH_ALL", "@INVALID")
        .tx(tx(0, ins, swap_change_outs(95, 285, 50, 5, 15)))
        .accepts();
}

#[test]
fn swap_after_expiry_and_any_locktime_accepts() {
    let mut t = tx(0, reserves(), swap_change_outs(95, 285, 50, 5, 15));
    t.locktime = EXPIRY + 1000;
    sel("Left((5, true))").tx(t).accepts();
}

#[test]
fn swap_with_change_rejections() {
    let good = || swap_change_outs(95, 285, 50, 5, 15);
    // wrong index
    sel("Left((5, true))").tx(tx(2, vec![inp(COL, 100, 0x51), inp(PRE, 300, 0x51), inp(COL, 1, 0x51)], good())).rejects();
    // scripts of inputs differ
    sel("Left((5, true))").tx(tx(0, vec![inp(COL, 100, 0x51), inp(PRE, 300, 0x53)], good())).rejects();
    // missing input 1
    sel("Left((5, true))").tx(tx(0, vec![inp(COL, 100, 0x51)], good())).rejects();
    // wrong change amounts
    sel("Left((5, true))").tx(tx(0, reserves(), swap_change_outs(94, 285, 50, 5, 15))).rejects();
    sel("Left((5, true))").tx(tx(0, reserves(), swap_change_outs(95, 284, 50, 5, 15))).rejects();
    // wrong settlement
    sel("Left((5, true))").tx(tx(0, reserves(), swap_change_outs(95, 285, 51, 5, 15))).rejects();
    sel("Left((5, true))").tx(tx(0, reserves(), swap_change_outs(95, 285, 49, 5, 15))).rejects();
    // wrong recipients
    sel("Left((5, true))").tx(tx(0, reserves(), swap_change_outs(95, 285, 50, 4, 15))).rejects();
    sel("Left((5, true))").tx(tx(0, reserves(), swap_change_outs(95, 285, 50, 5, 16))).rejects();
    // change output script not the reserve script
    let mut o = good();
    o[0].script = vec![0x99];
    sel("Left((5, true))").tx(tx(0, reserves(), o)).rejects();
    let mut o = good();
    o[1].script = vec![0x99];
    sel("Left((5, true))").tx(tx(0, reserves(), o)).rejects();
    // change assets
    let mut o = good();
    o[0].asset = OTHER;
    sel("Left((5, true))").tx(tx(0, reserves(), o)).rejects();
    let mut o = good();
    o[1].asset = COL;
    sel("Left((5, true))").tx(tx(0, reserves(), o)).rejects();
    // settlement script / asset
    let mut o = good();
    o[2].script = vec![0x99];
    sel("Left((5, true))").tx(tx(0, reserves(), o)).rejects();
    let mut o = good();
    o[2].asset = OTHER;
    sel("Left((5, true))").tx(tx(0, reserves(), o)).rejects();
    // recipient assets
    let mut o = good();
    o[3].asset = OTHER;
    sel("Left((5, true))").tx(tx(0, reserves(), o)).rejects();
    let mut o = good();
    o[4].asset = OTHER;
    sel("Left((5, true))").tx(tx(0, reserves(), o)).rejects();
    // missing output
    let mut o = good();
    o.pop();
    sel("Left((5, true))").tx(tx(0, reserves(), o)).rejects();
    // borrow: c > c_available
    sel("Left((101, true))").tx(tx(0, reserves(), swap_change_outs(0, 0, 1010, 101, 303))).rejects();
    // borrow: premium p > p_available
    let ins = vec![inp(COL, 100, 0x51), inp(PRE, 14, 0x51)];
    sel("Left((5, true))").tx(tx(0, ins, swap_change_outs(95, 0, 50, 5, 15))).rejects();
}

#[test]
fn swap_without_change() {
    let outs = vec![out(SET, 1000, 0x51), out(COL, 100, 0xaa), out(PRE, 300, 0xbb)];
    sel("Left((100, false))").tx(tx(0, reserves(), outs.clone())).accepts();
    sel("Left((100, false))").tx(tx(1, reserves(), outs.clone())).accepts();
    // partial exchange without change rejects
    let part = vec![out(SET, 50, 0x51), out(COL, 5, 0xaa), out(PRE, 15, 0xbb)];
    sel("Left((5, false))").tx(tx(0, reserves(), part)).rejects();
    // premium mismatch only
    let ins = vec![inp(COL, 100, 0x51), inp(PRE, 301, 0x51)];
    sel("Left((100, false))").tx(tx(0, ins, outs.clone())).rejects();
    // output errors
    let mut o = outs.clone();
    o[0].amount = 999;
    sel("Left((100, false))").tx(tx(0, reserves(), o)).rejects();
    let mut o = outs.clone();
    o[1].amount = 99;
    sel("Left((100, false))").tx(tx(0, reserves(), o)).rejects();
    // extra outputs / no reserve change outputs required
    let mut o = outs;
    o.push(Output::fee(1));
    sel("Left((100, false))").tx(tx(0, reserves(), o)).accepts();
}

#[test]
fn premium_product_overflow_rejects_and_exact_fits() {
    // PREMIUM_PER_COLLATERAL = 2^63, c = 2 -> product 2^64: high limb nonzero
    let big = || base().param("PREMIUM_PER_COLLATERAL", "9223372036854775808").param("COLLATERAL_PER_CONTRACT", "1");
    let ins = vec![inp(COL, 5, 0x51), inp(PRE, u64::MAX, 0x51)];
    let outs = vec![out(COL, 3, 0x51), out(PRE, 0, 0x51), out(SET, 2, 0x51), out(COL, 2, 0xaa), out(PRE, 0, 0xbb)];
    big().witness("PATH", "Left((2, true))").tx(tx(0, ins.clone(), outs)).rejects();
    // c = 1 -> p = 2^63 fits
    let outs = vec![
        out(COL, 4, 0x51),
        out(PRE, u64::MAX - (1u64 << 63), 0x51),
        out(SET, 1, 0x51),
        out(COL, 1, 0xaa),
        out(PRE, 1u64 << 63, 0xbb),
    ];
    big().witness("PATH", "Left((1, true))").tx(tx(0, ins, outs)).accepts();
}

#[test]
fn zero_collateral_per_contract_requires_zero() {
    let z = || base().param("COLLATERAL_PER_CONTRACT", "0").witness("PATH", "Left((0, true))");
    z().tx(tx(0, reserves(), swap_change_outs(100, 300, 0, 0, 0))).accepts();
    // s != 0 -> (0, s) remainder nonzero
    z().tx(tx(0, reserves(), swap_change_outs(100, 300, 7, 0, 0))).rejects();
    // c != 0 can never satisfy
    base().param("COLLATERAL_PER_CONTRACT", "0").witness("PATH", "Left((5, true))")
        .tx(tx(0, reserves(), swap_change_outs(95, 285, 0, 5, 15))).rejects();
}

// ---------- withdrawal ----------
#[test]
fn withdrawal() {
    let ins = vec![inp(SET, 777, 0x51), inp(SET, 5, 0x51)];
    let outs = vec![out(SET, 777, 0xcc)];
    sel("Right(Left(()))").tx(tx(0, ins.clone(), outs.clone())).accepts();
    // another input need not be consumed / arbitrary extra outputs
    sel("Right(Left(()))").tx(tx(0, vec![inp(SET, 777, 0x51)], vec![out(SET, 777, 0xcc), Output::fee(1)])).accepts();
    // locktime irrelevant
    let mut t = tx(0, ins.clone(), outs.clone());
    t.locktime = 0;
    sel("Right(Left(()))").tx(t).accepts();
    // wrong index
    sel("Right(Left(()))").tx(tx(1, ins.clone(), outs.clone())).rejects();
    // bad signatures
    sel("Right(Left(()))").witness("USER_SIGHASH_ALL", "@SIG2").tx(tx(0, ins.clone(), outs.clone())).rejects();
    sel("Right(Left(()))").witness("USER_SIGHASH_ALL", "@INVALID").tx(tx(0, ins.clone(), outs.clone())).rejects();
    // output errors
    sel("Right(Left(()))").tx(tx(0, ins.clone(), vec![out(SET, 776, 0xcc)])).rejects();
    sel("Right(Left(()))").tx(tx(0, ins.clone(), vec![out(COL, 777, 0xcc)])).rejects();
    sel("Right(Left(()))").tx(tx(0, ins.clone(), vec![])).rejects();
    // input asset wrong
    sel("Right(Left(()))").tx(tx(0, vec![inp(COL, 777, 0x51)], outs.clone())).rejects();
    // signature commits to outputs
    let changed = tx(0, ins.clone(), vec![out(SET, 777, 0xdd)]);
    sel("Right(Left(()))").signed_tx(tx(0, ins, outs)).tx(changed).rejects();
}

// ---------- reclaim ----------
fn reclaim_tx(lock: u32, seq: u32) -> Tx {
    let mut ins = reserves();
    ins[0].sequence = seq;
    let mut t = tx(0, ins, vec![out(COL, 100, 0xaa), out(PRE, 300, 0xbb)]);
    t.locktime = lock;
    t
}

#[test]
fn reclaim_accepts() {
    sel("Right(Right(()))").tx(reclaim_tx(EXPIRY, 0xffff_fffe)).accepts();
    sel("Right(Right(()))").tx(reclaim_tx(EXPIRY + 10, 0xffff_fffe)).accepts();
    let mut t = reclaim_tx(EXPIRY, 0xffff_fffe);
    t.index = 1;
    sel("Right(Right(()))").tx(t).accepts();
    // zero-amount reserves
    let mut t = tx(0, vec![inp(COL, 0, 0x51), inp(PRE, 0, 0x51)], vec![out(COL, 0, 1), out(PRE, 0, 2)]);
    t.locktime = EXPIRY;
    sel("Right(Right(()))").tx(t).accepts();
}

#[test]
fn reclaim_rejections() {
    sel("Right(Right(()))").tx(reclaim_tx(EXPIRY - 1, 0xffff_fffe)).rejects();
    sel("Right(Right(()))").tx(reclaim_tx(0, 0xffff_fffe)).rejects();
    // all sequences final -> effective lock zero
    let mut t = reclaim_tx(EXPIRY, 0xffff_ffff);
    t.inputs[1].sequence = 0xffff_ffff;
    sel("Right(Right(()))").tx(t).rejects();
    // block-height locktime of larger numeric magnitude is the wrong unit
    sel("Right(Right(()))").tx(reclaim_tx(499_999_999, 0xffff_fffe)).rejects();
    // signatures
    sel("Right(Right(()))").witness("USER_SIGHASH_ALL", "@SIG2").tx(reclaim_tx(EXPIRY, 0xffff_fffe)).rejects();
    sel("Right(Right(()))").witness("USER_SIGHASH_ALL", "@INVALID").tx(reclaim_tx(EXPIRY, 0xffff_fffe)).rejects();
    // index
    let mut t = reclaim_tx(EXPIRY, 0xffff_fffe);
    t.inputs.push(inp(COL, 1, 0x51));
    t.index = 2;
    sel("Right(Right(()))").tx(t).rejects();
    // differing scripts
    let mut t = reclaim_tx(EXPIRY, 0xffff_fffe);
    t.inputs[1].script = vec![0x53];
    sel("Right(Right(()))").tx(t).rejects();
    // input assets
    let mut t = reclaim_tx(EXPIRY, 0xffff_fffe);
    t.inputs[0].asset = OTHER;
    sel("Right(Right(()))").tx(t).rejects();
    let mut t = reclaim_tx(EXPIRY, 0xffff_fffe);
    t.inputs[1].asset = COL;
    sel("Right(Right(()))").tx(t).rejects();
    // outputs
    let mut t = reclaim_tx(EXPIRY, 0xffff_fffe);
    t.outputs[0].amount = 99;
    sel("Right(Right(()))").tx(t).rejects();
    let mut t = reclaim_tx(EXPIRY, 0xffff_fffe);
    t.outputs[1].asset = OTHER;
    sel("Right(Right(()))").tx(t).rejects();
    let mut t = reclaim_tx(EXPIRY, 0xffff_fffe);
    t.outputs.truncate(1);
    sel("Right(Right(()))").tx(t).rejects();
}

#[test]
fn signature_witness_unchecked_for_swap_but_present() {
    // swap with an invalid signature accepts (read independently, verified only for withdraw/reclaim)
    sel("Left((5, true))").witness("USER_SIGHASH_ALL", "@INVALID")
        .tx(tx(0, reserves(), swap_change_outs(95, 285, 50, 5, 15))).accepts();
}

#[test]
fn lib_helper_sub_checked_edges() {
    let src = format!("{} fn main() {{ assert!(jet::eq_64(sub_checked(5, 5), 0)); assert!(jet::eq_64(sub_checked(18446744073709551615, 0), 18446744073709551615)); }}", LIB.replace("pub fn", "fn"));
    Spend::new(&src).accepts();
    let bad = format!("{} fn main() {{ let _: u64 = sub_checked(4, 5); }}", LIB.replace("pub fn", "fn"));
    Spend::new(&bad).rejects();
}
