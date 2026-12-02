mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
const LIB: &str = include_str!("../simf/lib/checks.simf");

const C: [u8; 32] = [0x11; 32];
const P: [u8; 32] = [0x22; 32];
const S: [u8; 32] = [0x33; 32];
const RES: &[u8] = &[0x51];
const OTHER: &[u8] = &[0x52];

fn hex32(b: [u8; 32]) -> String {
    format!("0x{}", hex::encode(b))
}

fn spend<'a>(selector: &str) -> Spend<'a> {
    Spend::new(SOURCE)
        .param("COLLATERAL_ASSET", &hex32(C))
        .param("PREMIUM_ASSET", &hex32(P))
        .param("SETTLEMENT_ASSET", &hex32(S))
        .param("COLLATERAL_PER_CONTRACT", "10")
        .param("PREMIUM_PER_COLLATERAL", "3")
        .param("EXPIRY_TIME", "1700000000")
        .param("USER_PUBKEY", "@PK1")
        .witness("SELECTOR", selector)
        .witness("USER_SIGHASH_ALL", "@INVALID")
}

fn inp(asset: [u8; 32], amount: u64, script: &[u8]) -> Input {
    Input { asset, amount, script: script.to_vec(), ..Default::default() }
}
fn out(asset: [u8; 32], amount: u64, script: &[u8]) -> Output {
    Output { asset, amount, script: script.to_vec() }
}

fn reserves() -> Vec<Input> {
    vec![inp(C, 100, RES), Input { txid: [9; 32], ..inp(P, 300, RES) }]
}

fn tx(inputs: Vec<Input>, outputs: Vec<Output>, index: usize) -> Tx {
    Tx { inputs, outputs, index, ..Default::default() }
}

// ---------- swap ----------
fn swap_change_outs() -> Vec<Output> {
    vec![
        out(C, 60, RES),
        out(P, 180, RES),
        out(S, 400, RES),
        out(C, 40, OTHER),
        out(P, 120, OTHER),
        Output::fee(1000),
    ]
}
fn swap_full_outs() -> Vec<Output> {
    vec![out(S, 1000, RES), out(C, 100, OTHER), out(P, 300, OTHER), Output::fee(1000)]
}

#[test]
fn swap_with_change_accepts_at_both_inputs() {
    for idx in 0..2 {
        spend("Left((40, true))").tx(tx(reserves(), swap_change_outs(), idx)).accepts();
    }
}

#[test]
fn swap_without_change_accepts() {
    for idx in 0..2 {
        spend("Left((100, false))").tx(tx(reserves(), swap_full_outs(), idx)).accepts();
    }
}

#[test]
fn swap_zero_change_allowed_with_flag() {
    let outs = vec![out(C, 0, RES), out(P, 0, RES), out(S, 1000, RES), out(C, 100, OTHER), out(P, 300, OTHER)];
    spend("Left((100, true))").tx(tx(reserves(), outs, 0)).accepts();
}

#[test]
fn swap_ignores_input_asset_ids_and_needs_no_signature_or_time() {
    let ins = vec![inp(S, 100, RES), Input { txid: [9; 32], ..inp(C, 300, RES) }];
    spend("Left((40, true))").tx(tx(ins, swap_change_outs(), 0)).accepts();
}

#[test]
fn swap_zero_exchange() {
    let outs = vec![out(C, 100, RES), out(P, 300, RES), out(S, 0, RES), out(C, 0, OTHER), out(P, 0, OTHER)];
    spend("Left((0, true))").tx(tx(reserves(), outs, 0)).accepts();
}

#[test]
fn swap_rejects_bad_index_and_scripts() {
    let mut three = reserves();
    three.push(Input { txid: [8; 32], ..inp(C, 5, RES) });
    spend("Left((40, true))").tx(tx(three, swap_change_outs(), 2)).rejects();
    let mixed = vec![inp(C, 100, RES), Input { txid: [9; 32], ..inp(P, 300, OTHER) }];
    spend("Left((40, true))").tx(tx(mixed, swap_change_outs(), 0)).rejects();
}

#[test]
fn swap_rejects_wrong_outputs() {
    let t = |f: &dyn Fn(&mut Vec<Output>)| {
        let mut o = swap_change_outs();
        f(&mut o);
        tx(reserves(), o, 0)
    };
    spend("Left((40, true))").tx(t(&|o| o[0].amount = 59)).rejects();
    spend("Left((40, true))").tx(t(&|o| o[0].asset = P)).rejects();
    spend("Left((40, true))").tx(t(&|o| o[0].script = OTHER.to_vec())).rejects();
    spend("Left((40, true))").tx(t(&|o| o[1].amount = 181)).rejects();
    spend("Left((40, true))").tx(t(&|o| o[1].asset = C)).rejects();
    spend("Left((40, true))").tx(t(&|o| o[1].script = OTHER.to_vec())).rejects();
    spend("Left((40, true))").tx(t(&|o| o[2].amount = 399)).rejects();
    spend("Left((40, true))").tx(t(&|o| o[2].amount = 401)).rejects();
    spend("Left((40, true))").tx(t(&|o| o[2].asset = C)).rejects();
    spend("Left((40, true))").tx(t(&|o| o[2].script = OTHER.to_vec())).rejects();
    spend("Left((40, true))").tx(t(&|o| o[3].amount = 39)).rejects();
    spend("Left((40, true))").tx(t(&|o| o[3].asset = P)).rejects();
    spend("Left((40, true))").tx(t(&|o| o[4].amount = 119)).rejects();
    spend("Left((40, true))").tx(t(&|o| o[4].asset = C)).rejects();
    // missing recipient output
    spend("Left((40, true))").tx(t(&|o| { o.truncate(4); })).rejects();
}

#[test]
fn swap_settlement_must_be_multiple_of_ratio() {
    let mut o = swap_change_outs();
    o[2].amount = 405; // 405/10 = 40 rem 5
    spend("Left((40, true))").tx(tx(reserves(), o, 0)).rejects();
}

#[test]
fn swap_borrow_and_no_change_mismatch() {
    // c > c_available -> borrow
    spend("Left((101, true))").tx(tx(reserves(), swap_change_outs(), 0)).rejects();
    // p > p_available: c=100 ok, premium reserve only 299
    let ins = vec![inp(C, 100, RES), Input { txid: [9; 32], ..inp(P, 299, RES) }];
    let outs = vec![out(C, 0, RES), out(P, 0, RES), out(S, 1000, RES), out(C, 100, OTHER), out(P, 300, OTHER)];
    spend("Left((100, true))").tx(tx(ins, outs, 0)).rejects();
    // no change but partial
    spend("Left((40, false))").tx(tx(reserves(), swap_change_outs(), 0)).rejects();
    let outs = vec![out(S, 400, RES), out(C, 40, OTHER), out(P, 120, OTHER)];
    spend("Left((40, false))").tx(tx(reserves(), outs, 0)).rejects();
    // premium mismatch only: c == c_available but p != p_available
    let ins = vec![inp(C, 100, RES), Input { txid: [9; 32], ..inp(P, 301, RES) }];
    spend("Left((100, false))").tx(tx(ins, swap_full_outs(), 0)).rejects();
}

#[test]
fn swap_product_high_limb_must_be_zero() {
    // c * 3 overflows 64 bits; reserve amounts can't match anyway, but the high-limb check is what trips.
    let big = u64::MAX / 2;
    let ins = vec![inp(C, big, RES), Input { txid: [9; 32], ..inp(P, u64::MAX, RES) }];
    let outs = vec![out(C, 0, RES), out(P, 0, RES), out(S, 0, RES), out(C, big, OTHER), out(P, 0, OTHER)];
    spend(&format!("Left(({}, true))", big)).tx(tx(ins, outs, 0)).rejects();
}

#[test]
fn swap_large_product_below_overflow_accepts() {
    // Use ratio 1 for settlement so s = c is representable; premium ratio 3 and c = u64::MAX/3 fits exactly.
    let c = u64::MAX / 3;
    let p = c * 3;
    let ins = vec![inp(C, c, RES), Input { txid: [9; 32], ..inp(P, p, RES) }];
    let outs = vec![out(S, c, RES), out(C, c, OTHER), out(P, p, OTHER)];
    spend(&format!("Left(({}, false))", c)).param("COLLATERAL_PER_CONTRACT", "1").tx(tx(ins.clone(), outs.clone(), 0)).accepts();
    // one more collateral unit overflows the 64-bit product: reject at the high-limb check
    let c2 = c + 1;
    let ins = vec![inp(C, c2, RES), Input { txid: [9; 32], ..inp(P, u64::MAX, RES) }];
    let outs = vec![out(S, c2, RES), out(C, c2, OTHER), out(P, u64::MAX, OTHER)];
    spend(&format!("Left(({}, false))", c2)).param("COLLATERAL_PER_CONTRACT", "1").tx(tx(ins, outs, 0)).rejects();
}

#[test]
fn swap_zero_ratio_requires_zero() {
    let z = |sel: &str, s: u64, c: u64| {
        let outs = vec![out(S, s, RES), out(C, c, OTHER), out(P, 0, OTHER)];
        let ins = vec![inp(C, c, RES), Input { txid: [9; 32], ..inp(P, 0, RES) }];
        Spend::new(SOURCE)
            .param("COLLATERAL_ASSET", &hex32(C))
            .param("PREMIUM_ASSET", &hex32(P))
            .param("SETTLEMENT_ASSET", &hex32(S))
            .param("COLLATERAL_PER_CONTRACT", "0")
            .param("PREMIUM_PER_COLLATERAL", "3")
            .param("EXPIRY_TIME", "1700000000")
            .param("USER_PUBKEY", "@PK1")
            .witness("SELECTOR", sel)
            .witness("USER_SIGHASH_ALL", "@INVALID")
            .tx(tx(ins, outs, 0))
    };
    z("Left((0, false))", 0, 0).accepts();
    z("Left((0, false))", 5, 0).rejects(); // (0, s) with s != 0
}

// ---------- withdrawal ----------
fn wd_tx(idx: usize, in_asset: [u8; 32], out_asset: [u8; 32], out_amt: u64) -> Tx {
    let ins = vec![inp(in_asset, 777, RES), Input { txid: [9; 32], ..inp(S, 5, RES) }];
    tx(ins, vec![out(out_asset, out_amt, OTHER), Output::fee(1000)], idx)
}

#[test]
fn withdraw_accepts_with_signature() {
    spend("Right(Left(()))").witness("USER_SIGHASH_ALL", "@SIG1").tx(wd_tx(0, S, S, 777)).accepts();
    // no time lock, any script, extra inputs allowed
}

#[test]
fn withdraw_rejections() {
    let w = || spend("Right(Left(()))").witness("USER_SIGHASH_ALL", "@SIG1");
    w().witness("USER_SIGHASH_ALL", "@SIG2").tx(wd_tx(0, S, S, 777)).rejects();
    w().witness("USER_SIGHASH_ALL", "@INVALID").tx(wd_tx(0, S, S, 777)).rejects();
    w().tx(wd_tx(1, S, S, 777)).rejects();
    w().tx(wd_tx(0, C, S, 777)).rejects();
    w().tx(wd_tx(0, S, C, 777)).rejects();
    w().tx(wd_tx(0, S, S, 776)).rejects();
    w().tx(wd_tx(0, S, S, 778)).rejects();
    w().tx(tx(vec![inp(S, 777, RES)], vec![], 0)).rejects();
}

#[test]
fn withdraw_signature_covers_outputs() {
    spend("Right(Left(()))")
        .witness("USER_SIGHASH_ALL", "@SIG1")
        .signed_tx(wd_tx(0, S, S, 777))
        .tx(Tx { outputs: vec![out(S, 777, RES), Output::fee(1000)], ..wd_tx(0, S, S, 777) })
        .rejects();
}

// ---------- reclaim ----------
fn rc_tx(idx: usize, locktime: u32) -> Tx {
    let ins = vec![inp(C, 100, RES), Input { txid: [9; 32], ..inp(P, 300, RES) }];
    Tx { locktime, ..tx(ins, vec![out(C, 100, OTHER), out(P, 300, OTHER), Output::fee(1000)], idx) }
}

const EXP: u32 = 1_700_000_000;

fn rc() -> Spend<'static> {
    spend("Right(Right(()))").witness("USER_SIGHASH_ALL", "@SIG1")
}

#[test]
fn reclaim_accepts_at_expiry_boundary() {
    for idx in 0..2 {
        rc().tx(rc_tx(idx, EXP)).accepts();
        rc().tx(rc_tx(idx, EXP + 1)).accepts();
    }
}

#[test]
fn reclaim_rejects_before_expiry_or_final_sequence() {
    rc().tx(rc_tx(0, EXP - 1)).rejects();
    rc().tx(rc_tx(0, 0)).rejects();
    rc().tx(rc_tx(0, 1000)).rejects(); // a height, not a time
    let mut t = rc_tx(0, EXP);
    for i in t.inputs.iter_mut() {
        i.sequence = 0xffff_ffff;
    }
    rc().tx(t).rejects();
}

#[test]
fn reclaim_rejects_bad_signature_and_shape() {
    rc().witness("USER_SIGHASH_ALL", "@SIG2").tx(rc_tx(0, EXP)).rejects();
    rc().witness("USER_SIGHASH_ALL", "@INVALID").tx(rc_tx(0, EXP)).rejects();
    let cases: Vec<Box<dyn Fn(&mut Tx)>> = vec![
        Box::new(|t| t.outputs[0].amount = 99),
        Box::new(|t| t.outputs[0].asset = P),
        Box::new(|t| t.outputs[1].asset = C),
        Box::new(|t| t.outputs[1].amount = 301),
        Box::new(|t| t.inputs[0].asset = P),
        Box::new(|t| t.inputs[1].asset = C),
        Box::new(|t| t.inputs[1].script = OTHER.to_vec()),
        Box::new(|t| t.outputs.truncate(1)),
    ];
    for f in cases {
        let mut t = rc_tx(0, EXP);
        f(&mut t);
        rc().tx(t).rejects();
    }
    rc().tx(rc_tx(2, EXP)).rejects();
}

#[test]
fn reclaim_signature_covers_outputs() {
    let mut other = rc_tx(0, EXP);
    other.outputs[0].script = RES.to_vec();
    rc().signed_tx(rc_tx(0, EXP)).tx(other).rejects();
}

// ---------- helper ----------
fn settle(index: u32, ratio: u64, c: u64) -> Spend<'static> {
    let src = format!(
        "use crate::lib::checks::require_settlement; fn main() {{ require_settlement({}, {}, {}, {}); }}",
        index, hex32(S), ratio, c
    );
    Spend::new(&src)
}

#[test]
fn helper_require_settlement_edges() {
    let t = |amt: u64, asset: [u8; 32], script: &[u8]| tx(reserves(), vec![out(asset, amt, script)], 0);
    settle(0, 10, 4).tx(t(40, S, RES)).accepts();
    settle(0, 10, 4).tx(t(49, S, RES)).rejects();
    settle(0, 10, 4).tx(t(50, S, RES)).rejects();
    settle(0, 10, 4).tx(t(40, C, RES)).rejects();
    settle(0, 10, 4).tx(t(40, S, OTHER)).rejects();
    settle(1, 10, 4).tx(t(40, S, RES)).rejects(); // missing output
    settle(0, 0, 0).tx(t(0, S, RES)).accepts(); // zero divisor -> (0, s)
    settle(0, 0, 0).tx(t(1, S, RES)).rejects();
    settle(0, u64::MAX, 1).tx(t(u64::MAX, S, RES)).accepts();
    settle(0, 10, 0).tx(t(9, S, RES)).rejects(); // remainder nonzero
}

#[test]
fn contract_source_is_the_one_tested() {
    assert!(LIB.contains("pub fn require_settlement"));
}
