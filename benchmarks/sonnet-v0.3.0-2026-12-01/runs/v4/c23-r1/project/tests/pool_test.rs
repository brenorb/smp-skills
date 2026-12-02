mod common;
use common::{Input, Output, Spend, Tx};

const CREATE: &str = include_str!("../simf/contract.simf");
const SWAP_A: &str = include_str!("../simf/swap_a.simf");
const SWAP_B: &str = include_str!("../simf/swap_b.simf");
const REM_A: &str = include_str!("../simf/remove_a.simf");
const REM_B: &str = include_str!("../simf/remove_b.simf");
const LP_ADD: &str = include_str!("../simf/lp_add.simf");
const LP_REM: &str = include_str!("../simf/lp_remove.simf");

const A0: &str = "0x0101010101010101010101010101010101010101010101010101010101010101";
const A1: &str = "0x0202020202020202020202020202020202020202020202020202020202020202";
const LP: &str = "0x0303030303030303030303030303030303030303030303030303030303030303";
const L: u64 = 2_000_000_000_000_000;
const SELF: [u8; 1] = [0x51];

fn inp(i: u8, asset: u8, amount: u64) -> Input {
    Input { txid: [i + 10; 32], asset: [asset; 32], amount, script: SELF.to_vec(), ..Default::default() }
}
fn out(asset: u8, amount: u64, script: &[u8]) -> Output {
    Output { asset: [asset; 32], amount, script: script.to_vec() }
}
fn tx(inputs: Vec<Input>, outputs: Vec<Output>, index: usize) -> Tx {
    Tx { inputs, outputs, index, ..Default::default() }
}

fn positions(s: Spend<'_>) -> Spend<'_> {
    s.param("IN_A", "0").param("IN_B", "1").param("IN_LP", "2").param("IN_USER_LP", "3")
        .param("OUT_A", "0").param("OUT_B", "1").param("OUT_LP", "2")
}
fn swap(src: &str) -> Spend<'_> {
    positions(Spend::new(src)).param("ASSET0", A0).param("ASSET1", A1)
        .param("FEE_N", "997").param("FEE_D", "1000").param("FEE_F", "3")
}

// ---------- creation ----------
fn create(d0: u64, d1: u64, m: u64) -> Spend<'static> {
    let mut i0 = inp(0, 9, 1000);
    i0.issuance = Some(L);
    let t = tx(vec![i0], vec![out(1, d0, &[0x60]), out(2, d1, &[0x61]), out(7, L.wrapping_sub(m), &[0x62])], 0);
    let s = positions(Spend::new(CREATE)).param("ASSET0", A0).param("ASSET1", A1).param("IN_ISSUANCE", "0");
    s.witness("M", Box::leak(m.to_string().into_boxed_str())).tx(t)
}

#[test]
fn creation_bounds() {
    create(1_000_000, 1_000_000, 1_000_000).accepts();
    create(2, 3, 2).accepts();
    create(2, 3, 3).rejects(); // ceil at non-integral ratio
    create(1_000_000, 1_000_000, 999_999).rejects(); // strict upper bound
    create(1_000_000, 1_000_000, 1_000_001).rejects();
    create(0, 0, 0).accepts(); // 0 <= 0 < 1: no positive-m check
    create(5, 0, 0).accepts(); // no positive-m / deposit check
    create(u64::MAX, u64::MAX, u64::MAX).rejects(); // (m+1) wraps to 0
}

#[test]
fn creation_requirements() {
    let base = |o0: u8, o1: u8, issued: Option<u64>, o2amt: u64, o2asset: u8| {
        let mut i = inp(0, 9, 1000);
        i.issuance = issued;
        tx(vec![i], vec![out(o0, 100, &[0x60]), out(o1, 100, &[0x61]), out(o2asset, o2amt, &[0x62])], 0)
    };
    let s = |t: Tx| positions(Spend::new(CREATE)).param("ASSET0", A0).param("ASSET1", A1)
        .param("IN_ISSUANCE", "0").witness("M", "100").tx(t);
    s(base(1, 2, Some(L), L - 100, 7)).accepts();
    s(base(1, 2, Some(L), L - 100, 1)).accepts(); // output2 asset unchecked
    s(base(2, 2, Some(L), L - 100, 7)).rejects();
    s(base(1, 1, Some(L), L - 100, 7)).rejects();
    s(base(1, 2, Some(L - 1), L - 100, 7)).rejects();
    s(base(1, 2, None, L - 100, 7)).rejects();
    s(base(1, 2, Some(L), L - 99, 7)).rejects();
}

// ---------- swaps ----------
fn swap_tx(index: usize, r0: u64, r1: u64, n0: u64, n1: u64, o0s: &[u8], o1s: &[u8]) -> Tx {
    tx(vec![inp(0, 1, r0), inp(1, 2, r1)], vec![out(1, n0, o0s), out(2, n1, o1s)], index)
}

#[test]
fn swap_a_boundary() {
    swap(SWAP_A).tx(swap_tx(0, 1000, 2000, 1100, 1819, &SELF, &SELF)).accepts();
    swap(SWAP_A).tx(swap_tx(0, 1000, 2000, 1100, 1818, &SELF, &SELF)).rejects();
    swap(SWAP_A).tx(swap_tx(0, 1000, 2000, 1100, 5000, &SELF, &[0x99])).accepts(); // out1 script free
    swap(SWAP_A).tx(swap_tx(0, 1000, 2000, 1100, 1819, &[0x99], &SELF)).rejects();
    swap(SWAP_A).tx(swap_tx(0, 1000, 2000, 500, 5000, &SELF, &SELF)).accepts(); // no direction guard
}

#[test]
fn swap_a_assets_and_checked_helper() {
    let bad0 = tx(vec![inp(0, 1, 1000), inp(1, 2, 2000)], vec![out(5, 1100, &SELF), out(2, 1819, &SELF)], 0);
    swap(SWAP_A).tx(bad0).rejects();
    let bad1 = tx(vec![inp(0, 1, 1000), inp(1, 2, 2000)], vec![out(1, 1100, &SELF), out(5, 1819, &SELF)], 0);
    swap(SWAP_A).tx(bad1).rejects();
    swap(SWAP_A).tx(swap_tx(0, 1000, 2000, 1 << 63, u64::MAX, &SELF, &SELF)).rejects(); // high limb
    swap(SWAP_A).param("FEE_N", "1").param("FEE_D", "1").param("FEE_F", "1")
        .tx(swap_tx(0, 1000, 2000, u64::MAX, u64::MAX, &SELF, &SELF)).rejects(); // carry
    swap(SWAP_A).param("FEE_N", "1").param("FEE_D", "1").param("FEE_F", "1")
        .tx(swap_tx(0, 1000, 2000, 1000, 2000, &SELF, &SELF)).accepts();
    // F is a separate parameter: F=0 makes the same transaction fail
    swap(SWAP_A).param("FEE_F", "0").tx(swap_tx(0, 1000, 2000, 1100, 1819, &SELF, &SELF)).rejects();
}

#[test]
fn swap_b_boundary() {
    swap(SWAP_B).tx(swap_tx(1, 1000, 2000, 953, 2100, &SELF, &SELF)).accepts();
    swap(SWAP_B).tx(swap_tx(1, 1000, 2000, 952, 2100, &SELF, &SELF)).rejects();
    swap(SWAP_B).tx(swap_tx(1, 1000, 2000, 5000, 2100, &[0x99], &SELF)).accepts(); // out0 script free
    swap(SWAP_B).tx(swap_tx(1, 1000, 2000, 953, 2100, &SELF, &[0x99])).rejects();
    let bad = tx(vec![inp(0, 1, 1000), inp(1, 2, 2000)], vec![out(5, 953, &SELF), out(2, 2100, &SELF)], 1);
    swap(SWAP_B).tx(bad).rejects();
    swap(SWAP_B).tx(swap_tx(1, 1000, 2000, u64::MAX, 1 << 63, &SELF, &SELF)).rejects();
    swap(SWAP_B).param("FEE_N", "1").param("FEE_D", "1").param("FEE_F", "1")
        .tx(swap_tx(1, 1000, 2000, u64::MAX, u64::MAX, &SELF, &SELF)).rejects();
}

// ---------- removals ----------
fn rem_tx(index: usize, r0: u64, r1: u64, n0: u64, n1: u64, l: u64, l2: u64, user_asset: u8, o0s: &[u8], o1s: &[u8]) -> Tx {
    tx(
        vec![inp(0, 1, r0), inp(1, 2, r1), inp(2, 3, l), inp(3, user_asset, 777)],
        vec![out(1, n0, o0s), out(2, n1, o1s), out(3, l2, &SELF)],
        index,
    )
}
fn rem(src: &str) -> Spend<'_> { positions(Spend::new(src)).param("ASSET0", A0).param("ASSET1", A1).param("LP_ASSET", LP) }

#[test]
fn remove_a_bounds() {
    let l = 1_000_000_000_000_000u64; // s = 1e15; p0=100 of 1000 => b in [1e14, 1.01e14]
    let t = |n0, l2, ua| rem_tx(0, 1000, 2000, n0, 2000, l, l2, ua, &SELF, &[0x99]);
    rem(REM_A).tx(t(900, l + 100_000_000_000_000, 3)).accepts();
    rem(REM_A).tx(t(900, l + 101_000_000_000_000, 3)).accepts(); // inclusive upper
    rem(REM_A).tx(t(900, l + 101_000_000_000_001, 3)).rejects();
    rem(REM_A).tx(t(900, l + 99_999_999_999_999, 3)).rejects();
    rem(REM_A).tx(t(900, l + 100_000_000_000_000, 4)).rejects(); // input3 asset
    rem(REM_A).tx(t(1000, l, 3)).rejects(); // n0 < r0 strict
    rem(REM_A).tx(t(1001, l, 3)).rejects();
    rem(REM_A).tx(rem_tx(0, 1000, 2000, 900, 2000, l, l + 100_000_000_000_000, 3, &[0x99], &SELF)).rejects();
    let mut bad = t(900, l + 100_000_000_000_000, 3);
    bad.outputs[1].asset = [8; 32];
    rem(REM_A).tx(bad).rejects();
    // sibling reserve imposes no constraint
    rem(REM_A).tx(rem_tx(0, 1000, 2000, 900, 1, l, l + 100_000_000_000_000, 3, &SELF, &[0x99])).accepts();
}

#[test]
fn remove_b_bounds() {
    let l = 1_000_000_000_000_000u64; // r1=2000, p1=200 => b*2000 in [2e17, 2.01e17]
    let t = |n1, l2, ua| rem_tx(1, 1000, 2000, 1000, n1, l, l2, ua, &[0x99], &SELF);
    rem(REM_B).tx(t(1800, l + 100_000_000_000_000, 3)).accepts();
    rem(REM_B).tx(t(1800, l + 100_500_000_000_000, 3)).accepts();
    rem(REM_B).tx(t(1800, l + 100_500_000_000_001, 3)).rejects();
    rem(REM_B).tx(t(1800, l + 99_999_999_999_999, 3)).rejects();
    rem(REM_B).tx(t(1800, l + 100_000_000_000_000, 4)).rejects();
    rem(REM_B).tx(t(2000, l, 3)).rejects();
    rem(REM_B).tx(rem_tx(1, 1000, 2000, 1000, 1800, l, l + 100_000_000_000_000, 3, &SELF, &[0x99])).rejects();
}

// ---------- LP add ----------
fn lp_tx(index: usize, l: u64, l2: u64, n0: u64, n1: u64, o2asset: u8, o2s: &[u8]) -> Tx {
    tx(
        vec![inp(0, 1, 1000), inp(1, 2, 2000), inp(2, 3, l)],
        vec![out(1, n0, &[0x70]), out(2, n1, &[0x71]), out(o2asset, l2, o2s)],
        index,
    )
}
fn lpa() -> Spend<'static> { positions(Spend::new(LP_ADD)).param("LP_ASSET", LP) }

#[test]
fn lp_add_bounds() {
    let l = 1_000_000_000_000_000u64;
    let m = 100_000_000_000_000u64;
    lpa().tx(lp_tx(2, l, l - m, 1100, 2200, 3, &SELF)).accepts();
    lpa().tx(lp_tx(2, l, l - m + 1, 1100, 2200, 3, &SELF)).accepts(); // floor-1 at integral ratio
    lpa().tx(lp_tx(2, l, l - m - 1, 1100, 2200, 3, &SELF)).rejects();
    lpa().tx(lp_tx(2, l, l - m + 2, 1100, 2200, 3, &SELF)).rejects();
    lpa().tx(lp_tx(2, l, l - m, 1100, 2199, 3, &SELF)).rejects();
    lpa().tx(lp_tx(2, l, l - m, 1100, 2201, 3, &SELF)).rejects(); // strict upper
    lpa().tx(lp_tx(2, l, l, 1100, 2200, 3, &SELF)).rejects();
    lpa().tx(lp_tx(2, l, l + 5, 1100, 2200, 3, &SELF)).rejects();
    lpa().tx(lp_tx(2, l, l - m, 1100, 2200, 4, &SELF)).rejects(); // LP asset
    lpa().tx(lp_tx(2, l, l - m, 1100, 2200, 3, &[0x99])).rejects(); // self script
}

#[test]
fn lp_add_non_integral_deposit() {
    let l = 1_000_000_000_000_000u64;
    let t = tx(
        vec![inp(0, 1, 1000), inp(1, 2, 2001), inp(2, 3, l)],
        vec![out(1, 1003, &[0x70]), out(2, 2007, &[0x71]), out(3, l - 3_000_000_000_000, &SELF)],
        2,
    );
    lpa().tx(t.clone()).accepts(); // d1 = floor(3*2001/1000) = 6
    let mut t7 = t;
    t7.outputs[1].amount = 2008; // ceil not allowed
    lpa().tx(t7).rejects();
}

// ---------- LP remove ----------
fn lpr_tx(l: u64, l2: u64, o2asset: u8, o2s: &[u8], ua: u8, u: u64) -> Tx {
    tx(
        vec![inp(0, 1, 1000), inp(1, 2, 2000), inp(2, 3, l), inp(3, ua, u)],
        vec![out(1, 1, &[0x70]), out(2, 1, &[0x71]), out(o2asset, l2, o2s)],
        2,
    )
}
fn lpr() -> Spend<'static> { positions(Spend::new(LP_REM)).param("LP_ASSET", LP) }

#[test]
fn lp_remove_rules() {
    lpr().tx(lpr_tx(500, 600, 3, &SELF, 3, 100)).accepts(); // b == u
    lpr().tx(lpr_tx(500, 600, 3, &SELF, 3, 1000)).accepts();
    lpr().tx(lpr_tx(500, 601, 3, &SELF, 3, 100)).rejects();
    lpr().tx(lpr_tx(500, 500, 3, &SELF, 3, 100)).rejects();
    lpr().tx(lpr_tx(500, 400, 3, &SELF, 3, 100)).rejects();
    lpr().tx(lpr_tx(500, 600, 4, &SELF, 3, 100)).rejects();
    lpr().tx(lpr_tx(500, 600, 3, &[0x99], 3, 100)).rejects();
    lpr().tx(lpr_tx(500, 600, 3, &SELF, 4, 100)).rejects();
}
