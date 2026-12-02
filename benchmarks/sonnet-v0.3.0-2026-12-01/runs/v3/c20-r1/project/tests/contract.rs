mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

const COL: [u8; 32] = [1; 32];
const PREM: [u8; 32] = [2; 32];
const SET: [u8; 32] = [3; 32];
const OTHER: [u8; 32] = [9; 32];
const SCRIPT: u8 = 0x51;

fn hex32(b: [u8; 32]) -> String {
    format!("0x{}", b.iter().map(|x| format!("{x:02x}")).collect::<String>())
}

fn base<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
        .param("COLLATERAL_ASSET_ID", &hex32(COL))
        .param("PREMIUM_ASSET_ID", &hex32(PREM))
        .param("SETTLEMENT_ASSET_ID", &hex32(SET))
        .param("COLLATERAL_PER_CONTRACT", "1000")
        .param("PREMIUM_PER_COLLATERAL", "5")
        .param("EXPIRY_TIME", "1700000000")
        .param("USER_PUBLIC_KEY", "@PK1")
        .witness("USER_SIGHASH_ALL", "@SIG1")
}

const EXP: u32 = 1_700_000_000;

fn inp(asset: [u8; 32], amount: u64) -> Input {
    Input { asset, amount, script: vec![SCRIPT], ..Default::default() }
}
fn out(asset: [u8; 32], amount: u64, script: u8) -> Output {
    Output { asset, amount, script: vec![script] }
}

fn swap_sel(c: u64, change: bool) -> String {
    format!("Left(({c}, {change}))")
}
const WD: &str = "Right(Left(()))";
const RC: &str = "Right(Right(()))";

// ---- swap ----
fn swap_tx_change(c_av: u64, p_av: u64, c: u64, s: u64, index: usize) -> Tx {
    let p = c * 5;
    Tx {
        index,
        inputs: vec![inp(COL, c_av), inp(PREM, p_av)],
        outputs: vec![
            out(COL, c_av.wrapping_sub(c), SCRIPT),
            out(PREM, p_av.wrapping_sub(p), SCRIPT),
            out(SET, s, SCRIPT),
            out(COL, c, 0x60),
            out(PREM, p, 0x61),
            Output::fee(10),
        ],
        ..Default::default()
    }
}
fn swap_tx_full(c: u64, s: u64, index: usize) -> Tx {
    Tx {
        index,
        inputs: vec![inp(COL, c), inp(PREM, c * 5)],
        outputs: vec![out(SET, s, SCRIPT), out(COL, c, 0x60), out(PREM, c * 5, 0x61)],
        ..Default::default()
    }
}

#[test]
fn swap_with_change_accepts_both_indices_no_sig_needed() {
    for idx in [0, 1] {
        base().witness("SELECTOR", &swap_sel(40, true)).witness("USER_SIGHASH_ALL", "@INVALID")
            .tx(swap_tx_change(100, 500, 40, 40_000, idx)).accepts();
    }
}

#[test]
fn swap_with_change_zero_change_allowed() {
    // c == available: change outputs of zero value
    base().witness("SELECTOR", &swap_sel(100, true)).tx(swap_tx_change(100, 500, 100, 100_000, 0)).accepts();
}

#[test]
fn swap_with_change_rejections() {
    let sel = swap_sel(40, true);
    let ok = || base().witness("SELECTOR", &sel);
    // c > available -> borrow
    ok().tx(swap_tx_change(30, 500, 40, 40_000, 0)).rejects();
    // p > available -> borrow
    let mut t = swap_tx_change(100, 500, 40, 40_000, 0);
    t.inputs[1].amount = 100;
    t.outputs[1].amount = 0;
    ok().tx(t).rejects();
    // wrong settlement quantity
    ok().tx(swap_tx_change(100, 500, 40, 40_001, 0)).rejects();
    ok().tx(swap_tx_change(100, 500, 40, 39_000, 0)).rejects();
    // wrong index
    ok().tx(swap_tx_change(100, 500, 40, 40_000, 2)).rejects();
    // change output wrong amounts / assets / scripts
    let mut t = swap_tx_change(100, 500, 40, 40_000, 0);
    t.outputs[0].amount = 59;
    ok().tx(t).rejects();
    let mut t = swap_tx_change(100, 500, 40, 40_000, 0);
    t.outputs[1].amount = 301;
    ok().tx(t).rejects();
    let mut t = swap_tx_change(100, 500, 40, 40_000, 0);
    t.outputs[0].asset = OTHER;
    ok().tx(t).rejects();
    let mut t = swap_tx_change(100, 500, 40, 40_000, 0);
    t.outputs[1].asset = OTHER;
    ok().tx(t).rejects();
    let mut t = swap_tx_change(100, 500, 40, 40_000, 0);
    t.outputs[0].script = vec![0x70];
    ok().tx(t).rejects();
    let mut t = swap_tx_change(100, 500, 40, 40_000, 0);
    t.outputs[1].script = vec![0x70];
    ok().tx(t).rejects();
    // settlement output asset/script
    let mut t = swap_tx_change(100, 500, 40, 40_000, 0);
    t.outputs[2].asset = OTHER;
    ok().tx(t).rejects();
    let mut t = swap_tx_change(100, 500, 40, 40_000, 0);
    t.outputs[2].script = vec![0x70];
    ok().tx(t).rejects();
    // recipient outputs
    let mut t = swap_tx_change(100, 500, 40, 40_000, 0);
    t.outputs[3].amount = 39;
    ok().tx(t).rejects();
    let mut t = swap_tx_change(100, 500, 40, 40_000, 0);
    t.outputs[3].asset = OTHER;
    ok().tx(t).rejects();
    let mut t = swap_tx_change(100, 500, 40, 40_000, 0);
    t.outputs[4].amount = 199;
    ok().tx(t).rejects();
    let mut t = swap_tx_change(100, 500, 40, 40_000, 0);
    t.outputs[4].asset = OTHER;
    ok().tx(t).rejects();
    // missing output 4
    let mut t = swap_tx_change(100, 500, 40, 40_000, 0);
    t.outputs.truncate(4);
    ok().tx(t).rejects();
    // input 1 with a different script
    let mut t = swap_tx_change(100, 500, 40, 40_000, 0);
    t.inputs[1].script = vec![0x52];
    ok().tx(t).rejects();
    // single input only
    let mut t = swap_tx_change(100, 500, 40, 40_000, 0);
    t.inputs.truncate(1);
    ok().tx(t).rejects();
}

#[test]
fn swap_does_not_check_input_assets_nor_time() {
    let mut t = swap_tx_change(100, 500, 40, 40_000, 0);
    t.inputs[0].asset = OTHER;
    t.inputs[1].asset = OTHER;
    t.locktime = 5_000; // after expiry, nonfinal sequence
    base().witness("SELECTOR", &swap_sel(40, true)).tx(t).accepts();
}

#[test]
fn swap_without_change() {
    let sel = swap_sel(40, false);
    let ok = || base().witness("SELECTOR", &sel);
    for idx in [0, 1] {
        ok().tx(swap_tx_full(40, 40_000, idx)).accepts();
    }
    // extra outputs / inputs are not restricted
    let mut t = swap_tx_full(40, 40_000, 0);
    t.outputs.push(out(OTHER, 7, 0x77));
    t.inputs.push(Input { txid: [7; 32], ..Default::default() });
    ok().tx(t).accepts();
    // c != c_available
    let mut t = swap_tx_full(40, 40_000, 0);
    t.inputs[0].amount = 41;
    ok().tx(t).rejects();
    // p != p_available
    let mut t = swap_tx_full(40, 40_000, 0);
    t.inputs[1].amount = 201;
    ok().tx(t).rejects();
    let mut t = swap_tx_full(40, 40_000, 0);
    t.inputs[1].amount = 199;
    ok().tx(t).rejects();
    // bad settlement, bad recipients
    ok().tx(swap_tx_full(40, 40_500, 0)).rejects();
    let mut t = swap_tx_full(40, 40_000, 0);
    t.outputs[1].amount = 39;
    ok().tx(t).rejects();
    let mut t = swap_tx_full(40, 40_000, 0);
    t.outputs[2].asset = OTHER;
    ok().tx(t).rejects();
    let mut t = swap_tx_full(40, 40_000, 0);
    t.outputs[0].script = vec![0x70];
    ok().tx(t).rejects();
}

#[test]
fn swap_premium_overflow_rejects() {
    // c * 2^63 overflows 64 bits for c=2
    let spend = |change: bool| {
        Spend::new(SOURCE)
            .param("COLLATERAL_ASSET_ID", &hex32(COL))
            .param("PREMIUM_ASSET_ID", &hex32(PREM))
            .param("SETTLEMENT_ASSET_ID", &hex32(SET))
            .param("COLLATERAL_PER_CONTRACT", "1")
            .param("PREMIUM_PER_COLLATERAL", "9223372036854775808")
            .param("EXPIRY_TIME", "1000")
            .param("USER_PUBLIC_KEY", "@PK1")
            .witness("USER_SIGHASH_ALL", "@SIG1")
            .witness("SELECTOR", &swap_sel(2, change))
    };
    let t = Tx {
        inputs: vec![inp(COL, 2), inp(PREM, u64::MAX)],
        outputs: vec![out(SET, 2, SCRIPT), out(COL, 2, 0x60), out(PREM, 0, 0x61)],
        ..Default::default()
    };
    spend(false).tx(t).rejects();
    // c=1 is fine (p = 2^63)
    let t = Tx {
        inputs: vec![inp(COL, 1), inp(PREM, 1 << 63)],
        outputs: vec![out(SET, 1, SCRIPT), out(COL, 1, 0x60), out(PREM, 1 << 63, 0x61)],
        ..Default::default()
    };
    let s = Spend::new(SOURCE)
        .param("COLLATERAL_ASSET_ID", &hex32(COL))
        .param("PREMIUM_ASSET_ID", &hex32(PREM))
        .param("SETTLEMENT_ASSET_ID", &hex32(SET))
        .param("COLLATERAL_PER_CONTRACT", "1")
        .param("PREMIUM_PER_COLLATERAL", "9223372036854775808")
        .param("EXPIRY_TIME", "1000")
        .param("USER_PUBLIC_KEY", "@PK1")
        .witness("USER_SIGHASH_ALL", "@SIG1")
        .witness("SELECTOR", &swap_sel(1, false));
    s.tx(t).accepts();
}

#[test]
fn swap_zero_multiplier_requires_zero() {
    let mk = |c: u64, s: u64| {
        Spend::new(SOURCE)
            .param("COLLATERAL_ASSET_ID", &hex32(COL))
            .param("PREMIUM_ASSET_ID", &hex32(PREM))
            .param("SETTLEMENT_ASSET_ID", &hex32(SET))
            .param("COLLATERAL_PER_CONTRACT", "0")
            .param("PREMIUM_PER_COLLATERAL", "5")
            .param("EXPIRY_TIME", "1000")
            .param("USER_PUBLIC_KEY", "@PK1")
            .witness("USER_SIGHASH_ALL", "@SIG1")
            .witness("SELECTOR", &swap_sel(c, false))
            .tx(swap_tx_full(c, s, 0))
    };
    mk(0, 0).accepts();
    mk(0, 5).rejects();
    mk(3, 0).rejects();
}

// ---- withdrawal ----
fn wd_tx(s: u64, idx: usize) -> Tx {
    Tx { index: idx, inputs: vec![inp(SET, s), inp(SET, 9)], outputs: vec![out(SET, s, 0x80), Output::fee(1)], ..Default::default() }
}

#[test]
fn withdraw_accepts_and_rejects() {
    let ok = || base().witness("SELECTOR", WD);
    ok().tx(wd_tx(777, 0)).accepts();
    // single input, extra other settlement UTXO not required
    let mut t = wd_tx(777, 0);
    t.inputs.truncate(1);
    ok().tx(t).accepts();
    // no time restriction
    let mut t = wd_tx(777, 0);
    t.locktime = 0;
    ok().tx(t).accepts();
    // bad signature
    ok().witness("USER_SIGHASH_ALL", "@SIG2").tx(wd_tx(777, 0)).rejects();
    ok().witness("USER_SIGHASH_ALL", "@INVALID").tx(wd_tx(777, 0)).rejects();
    // wrong index
    ok().tx(wd_tx(777, 1)).rejects();
    // input not settlement asset
    let mut t = wd_tx(777, 0);
    t.inputs[0].asset = OTHER;
    ok().tx(t).rejects();
    // output differs
    let mut t = wd_tx(777, 0);
    t.outputs[0].amount = 776;
    ok().tx(t).rejects();
    let mut t = wd_tx(777, 0);
    t.outputs[0].asset = OTHER;
    ok().tx(t).rejects();
    // signature covers outputs
    ok().signed_tx(wd_tx(777, 0)).tx(Tx { outputs: vec![out(SET, 777, 0x81), Output::fee(1)], ..wd_tx(777, 0) }).rejects();
}

// ---- reclaim ----
fn rc_tx(locktime: u32, seq: u32, idx: usize) -> Tx {
    Tx {
        index: idx,
        // `locktime` is an offset: 1000 == EXPIRY_TIME exactly, 999 one below, 1001 one above.
        locktime: if locktime == 0 { 1_000 } else { locktime + 1_699_999_000 },
        inputs: vec![
            Input { sequence: seq, ..inp(COL, 100) },
            Input { sequence: seq, ..inp(PREM, 500) },
        ],
        outputs: vec![out(COL, 100, 0x90), out(PREM, 500, 0x91)],
        ..Default::default()
    }
}

#[test]
fn reclaim_accepts_and_rejects() {
    let ok = || base().witness("SELECTOR", RC);
    for idx in [0, 1] {
        ok().tx(rc_tx(1000, 0xffff_fffe, idx)).accepts();
    }
    ok().tx(rc_tx(1001, 0xffff_fffe, 0)).accepts();
    // below expiry
    ok().tx(rc_tx(999, 0xffff_fffe, 0)).rejects();
    // final sequences -> effective lock time 0
    ok().tx(rc_tx(5000, 0xffff_ffff, 0)).rejects();
    // lock time in height units (< 500000000) vs expiry as time param
    ok().tx(rc_tx(0, 0xffff_fffe, 0)).rejects();
    // index 2
    let mut t = rc_tx(1000, 0xffff_fffe, 0);
    t.inputs.push(inp(COL, 1));
    t.index = 2;
    ok().tx(t).rejects();
    // signature
    ok().witness("USER_SIGHASH_ALL", "@SIG2").tx(rc_tx(1000, 0xffff_fffe, 0)).rejects();
    ok().witness("USER_SIGHASH_ALL", "@INVALID").tx(rc_tx(1000, 0xffff_fffe, 0)).rejects();
    // asset mismatch
    let mut t = rc_tx(1000, 0xffff_fffe, 0);
    t.inputs[0].asset = OTHER;
    ok().tx(t).rejects();
    let mut t = rc_tx(1000, 0xffff_fffe, 0);
    t.inputs[1].asset = OTHER;
    ok().tx(t).rejects();
    // scripts differ
    let mut t = rc_tx(1000, 0xffff_fffe, 0);
    t.inputs[1].script = vec![0x52];
    ok().tx(t).rejects();
    // outputs
    let mut t = rc_tx(1000, 0xffff_fffe, 0);
    t.outputs[0].amount = 99;
    ok().tx(t).rejects();
    let mut t = rc_tx(1000, 0xffff_fffe, 0);
    t.outputs[1].amount = 499;
    ok().tx(t).rejects();
    let mut t = rc_tx(1000, 0xffff_fffe, 0);
    t.outputs[0].asset = OTHER;
    ok().tx(t).rejects();
    let mut t = rc_tx(1000, 0xffff_fffe, 0);
    t.outputs[1].asset = OTHER;
    ok().tx(t).rejects();
    // missing output 1
    let mut t = rc_tx(1000, 0xffff_fffe, 0);
    t.outputs.truncate(1);
    ok().tx(t).rejects();
    // no ratio check, extra inputs/outputs allowed, any version
    let mut t = rc_tx(1000, 0xffff_fffe, 0);
    t.version = 1;
    t.outputs.push(out(OTHER, 3, 0x92));
    ok().tx(t).accepts();
    // signature covers outputs
    ok().signed_tx(rc_tx(1000, 0xffff_fffe, 0))
        .tx(Tx { outputs: vec![out(COL, 100, 0x99), out(PREM, 500, 0x91)], ..rc_tx(1000, 0xffff_fffe, 0) })
        .rejects();
}

#[test]
fn reclaim_height_locktime_is_not_a_time_lock() {
    // a height-type lock time (< 500_000_000) never satisfies a time expiry
    let mut t = rc_tx(1000, 0xffff_fffe, 0);
    t.locktime = 400_000_000;
    base().witness("SELECTOR", RC).tx(t).rejects();
    let mut t = rc_tx(1000, 0xffff_fffe, 0);
    t.locktime = EXP;
    base().witness("SELECTOR", RC).tx(t).accepts();
}

#[test]
fn selector_branches_are_separate() {
    // withdrawal spend shaped transaction does not pass as reclaim and vice versa
    base().witness("SELECTOR", RC).tx(wd_tx(777, 0)).rejects();
    base().witness("SELECTOR", WD).tx(rc_tx(1000, 0xffff_fffe, 0)).rejects();
}
