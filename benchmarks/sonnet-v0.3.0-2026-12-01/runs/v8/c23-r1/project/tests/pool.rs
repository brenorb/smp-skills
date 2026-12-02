mod common;
use common::{Input, Output, Spend, Tx};

const CREATE: &str = include_str!("../simf/contract.simf");
const A_SWAP: &str = include_str!("../simf/pool_a_swap.simf");
const B_SWAP: &str = include_str!("../simf/pool_b_swap.simf");
const A_REM: &str = include_str!("../simf/pool_a_remove.simf");
const B_REM: &str = include_str!("../simf/pool_b_remove.simf");
const LP_ADD: &str = include_str!("../simf/lp_add.simf");
const LP_REM: &str = include_str!("../simf/lp_remove.simf");

const A0: [u8; 32] = [0xa0; 32];
const A1: [u8; 32] = [0xb1; 32];
const LP: [u8; 32] = [0xc2; 32];
const L: u64 = 2_000_000_000_000_000;
const S: [u8; 2] = [0x51, 0x01]; // "current" script bytes
const OTHER: [u8; 2] = [0x51, 0x02];

fn lit(a: [u8; 32]) -> String {
    format!("0x{}", a.iter().map(|b| format!("{b:02x}")).collect::<String>())
}

fn sp<'a>(src: &str) -> Spend<'a> {
    Spend::new(src)
        .param("ASSET0", &lit(A0))
        .param("ASSET1", &lit(A1))
        .param("LP_ASSET", &lit(LP))
        .param("PREMINT", &L.to_string())
        .param("N", "997")
        .param("D", "1000")
        .param("F", "3")
        .param("IN_A", "0")
        .param("IN_B", "1")
        .param("IN_LP", "2")
        .param("IN_USER_LP", "3")
        .param("OUT_A", "0")
        .param("OUT_B", "1")
        .param("OUT_LP", "2")
}

fn inp(asset: [u8; 32], amount: u64, script: &[u8]) -> Input {
    Input { asset, amount, script: script.to_vec(), ..Default::default() }
}
fn out(asset: [u8; 32], amount: u64, script: &[u8]) -> Output {
    Output { asset, amount, script: script.to_vec() }
}

// ---------- swaps ----------
fn swap_tx(index: usize, n0: u64, n1: u64) -> Tx {
    // reserves 1000/1000; current script is S on input `index`.
    let (s0, s1) = if index == 0 { (&S, &OTHER) } else { (&OTHER, &S) };
    Tx {
        index,
        inputs: vec![inp(A0, 1000, s0), inp(A1, 1000, s1)],
        outputs: vec![out(A0, n0, s0), out(A1, n1, s1), out(A1, 5, &[0x77]), Output::fee(1)],
        ..Default::default()
    }
}

#[test]
fn a_swap_boundary() {
    sp(A_SWAP).tx(swap_tx(0, 1100, 910)).accepts();
    sp(A_SWAP).tx(swap_tx(0, 1100, 909)).rejects();
    // opposite direction also satisfied by the same formula (no direction guard)
    sp(A_SWAP).tx(swap_tx(0, 910, 1100)).accepts();
}

#[test]
fn a_swap_requirements() {
    // output0 script must be current
    let mut t = swap_tx(0, 1100, 910);
    t.outputs[0].script = OTHER.to_vec();
    sp(A_SWAP).tx(t).rejects();
    // output1 script is not checked
    let mut t = swap_tx(0, 1100, 910);
    t.outputs[1].script = vec![0x99];
    sp(A_SWAP).tx(t).accepts();
    // asset checks
    let mut t = swap_tx(0, 1100, 910);
    t.outputs[0].asset = A1;
    sp(A_SWAP).tx(t).rejects();
    let mut t = swap_tx(0, 1100, 910);
    t.outputs[1].asset = A0;
    sp(A_SWAP).tx(t).rejects();
    // missing output 1
    let mut t = swap_tx(0, 1100, 910);
    t.outputs = vec![t.outputs[0].clone()];
    sp(A_SWAP).tx(t).rejects();
    // sibling input asset is not checked
    let mut t = swap_tx(0, 1100, 910);
    t.inputs[1].asset = [9; 32];
    sp(A_SWAP).tx(t).accepts();
}

#[test]
fn a_swap_overflow_rules() {
    // high limb of r0*D: r0 = 2^60, D = 1000 -> reject
    let t = Tx {
        inputs: vec![inp(A0, 1 << 60, &S), inp(A1, 1, &OTHER)],
        outputs: vec![out(A0, 1, &S), out(A1, 1, &OTHER), Output::fee(1)],
        ..Default::default()
    };
    sp(A_SWAP).param("F", "0").param("N", "0").tx(t).rejects();
    // same shape but D=1: no overflow -> accepted (0 + 0)*1 >= 2^60 *1 *1 false -> use N=1
    let t = Tx {
        inputs: vec![inp(A0, 1, &S), inp(A1, 1, &OTHER)],
        outputs: vec![out(A0, 1, &S), out(A1, 1, &OTHER), Output::fee(1)],
        ..Default::default()
    };
    // carry: t1 = 1*F = 2^63, t2 = 1*N = 2^63 -> carry
    sp(A_SWAP).param("F", "9223372036854775808").param("N", "9223372036854775808").param("D", "1").tx(t.clone()).rejects();
    // no carry: F = 2^63-1, N = 1 -> adjusted = 2^63 ; 2^63*1 >= 1*1*1
    sp(A_SWAP).param("F", "9223372036854775807").param("N", "1").param("D", "1").tx(t.clone()).accepts();
    // high limb in n0*N
    let t2 = Tx {
        inputs: vec![inp(A0, 1, &S), inp(A1, 1, &OTHER)],
        outputs: vec![out(A0, 4, &S), out(A1, 1, &OTHER), Output::fee(1)],
        ..Default::default()
    };
    sp(A_SWAP).param("F", "1").param("N", "9223372036854775808").param("D", "1").tx(t2).rejects();
    // F is independent of D-N: F=0,N=1,D=1 -> n1*n0 >= r0*r1 with equal reserves
    sp(A_SWAP).param("F", "0").param("N", "1").param("D", "1").tx(t).accepts();
}

#[test]
fn b_swap_boundary_and_requirements() {
    sp(B_SWAP).tx(swap_tx(1, 910, 1100)).accepts();
    sp(B_SWAP).tx(swap_tx(1, 909, 1100)).rejects();
    // output1 script must be current
    let mut t = swap_tx(1, 910, 1100);
    t.outputs[1].script = OTHER.to_vec();
    sp(B_SWAP).tx(t).rejects();
    // output0 script not checked
    let mut t = swap_tx(1, 910, 1100);
    t.outputs[0].script = vec![0x99];
    sp(B_SWAP).tx(t).accepts();
    let mut t = swap_tx(1, 910, 1100);
    t.outputs[0].asset = A1;
    sp(B_SWAP).tx(t).rejects();
    let mut t = swap_tx(1, 910, 1100);
    t.outputs[1].asset = A0;
    sp(B_SWAP).tx(t).rejects();
    // overflow: r1*D high limb
    let t = Tx {
        index: 1,
        inputs: vec![inp(A0, 1, &OTHER), inp(A1, 1 << 60, &S)],
        outputs: vec![out(A0, 1, &OTHER), out(A1, 1, &S), Output::fee(1)],
        ..Default::default()
    };
    sp(B_SWAP).tx(t).rejects();
    // carry
    let t = Tx {
        index: 1,
        inputs: vec![inp(A0, 1, &OTHER), inp(A1, 1, &S)],
        outputs: vec![out(A0, 1, &OTHER), out(A1, 1, &S), Output::fee(1)],
        ..Default::default()
    };
    sp(B_SWAP).param("F", "9223372036854775808").param("N", "9223372036854775808").param("D", "1").tx(t.clone()).rejects();
    sp(B_SWAP).param("F", "9223372036854775807").param("N", "1").param("D", "1").tx(t).accepts();
}

// ---------- removals ----------
fn rem_tx(index: usize, n: u64, b: u64) -> Tx {
    // reserve 1000 -> n ; LP reserve 900_000 -> 900_000 + b ; s = L - 900_000 = ... use small L below
    let l = 900_000u64;
    let (s0, s1) = if index == 0 { (&S, &OTHER) } else { (&OTHER, &S) };
    let (n0, n1) = if index == 0 { (n, 1000) } else { (1000, n) };
    Tx {
        index,
        inputs: vec![inp(A0, 1000, s0), inp(A1, 1000, s1), inp(LP, l, &[0x61]), inp(LP, 0, &[0x62])],
        outputs: vec![
            out(A0, n0, s0),
            out(A1, n1, s1),
            out(LP, l + b, &[0x61]),
            Output::fee(1),
        ],
        ..Default::default()
    }
}
// With PREMINT = 1_000_000: s = 100_000; p = 100; bounds: 10_000 <= b <= 10_100.
fn rem(src: &str) -> Spend<'_> {
    sp(src).param("PREMINT", "1000000")
}

#[test]
fn a_remove_boundaries() {
    rem(A_REM).tx(rem_tx(0, 900, 10_000)).accepts();
    rem(A_REM).tx(rem_tx(0, 900, 10_100)).accepts();
    rem(A_REM).tx(rem_tx(0, 900, 9_999)).rejects();
    rem(A_REM).tx(rem_tx(0, 900, 10_101)).rejects();
}

#[test]
fn a_remove_requirements() {
    // n0 must be strictly < r0
    rem(A_REM).tx(rem_tx(0, 1000, 0)).rejects();
    rem(A_REM).tx(rem_tx(0, 1001, 0)).rejects();
    // output0 script must be current
    let mut t = rem_tx(0, 900, 10_000);
    t.outputs[0].script = OTHER.to_vec();
    rem(A_REM).tx(t).rejects();
    // output1 script not checked, but its asset is
    let mut t = rem_tx(0, 900, 10_000);
    t.outputs[1].script = vec![0x99];
    rem(A_REM).tx(t).accepts();
    let mut t = rem_tx(0, 900, 10_000);
    t.outputs[1].asset = A0;
    rem(A_REM).tx(t).rejects();
    let mut t = rem_tx(0, 900, 10_000);
    t.outputs[0].asset = A1;
    rem(A_REM).tx(t).rejects();
    // input3 asset must be LP; its amount is not inspected
    let mut t = rem_tx(0, 900, 10_000);
    t.inputs[3].asset = A0;
    rem(A_REM).tx(t).rejects();
    let mut t = rem_tx(0, 900, 10_000);
    t.inputs[3].amount = 123_456;
    rem(A_REM).tx(t).accepts();
    // LP reserve asset/script and increase are not checked: l' < l wraps b hugely -> bounds fail
    let mut t = rem_tx(0, 900, 10_000);
    t.outputs[2].asset = A0;
    t.outputs[2].script = vec![0x55];
    rem(A_REM).tx(t).accepts();
    let mut t = rem_tx(0, 900, 10_000);
    t.outputs[2].amount = 1;
    rem(A_REM).tx(t).rejects();
    // missing LP output
    let mut t = rem_tx(0, 900, 10_000);
    t.outputs.truncate(2);
    rem(A_REM).tx(t).rejects();
    // l > PREMINT wraps s: s=(1_000_000-900_000) fine; use PREMINT smaller => s wraps huge
    rem(A_REM).param("PREMINT", "0").tx(rem_tx(0, 900, 10_000)).rejects();
}

#[test]
fn b_remove_boundaries_and_requirements() {
    rem(B_REM).tx(rem_tx(1, 900, 10_000)).accepts();
    rem(B_REM).tx(rem_tx(1, 900, 10_100)).accepts();
    rem(B_REM).tx(rem_tx(1, 900, 9_999)).rejects();
    rem(B_REM).tx(rem_tx(1, 900, 10_101)).rejects();
    rem(B_REM).tx(rem_tx(1, 1000, 0)).rejects();
    let mut t = rem_tx(1, 900, 10_000);
    t.outputs[1].script = OTHER.to_vec();
    rem(B_REM).tx(t).rejects();
    let mut t = rem_tx(1, 900, 10_000);
    t.outputs[0].script = vec![0x99];
    rem(B_REM).tx(t).accepts();
    let mut t = rem_tx(1, 900, 10_000);
    t.inputs[3].asset = A1;
    rem(B_REM).tx(t).rejects();
    let mut t = rem_tx(1, 900, 10_000);
    t.outputs[0].asset = A1;
    rem(B_REM).tx(t).rejects();
    let mut t = rem_tx(1, 900, 10_000);
    t.outputs[1].asset = A0;
    rem(B_REM).tx(t).rejects();
}

#[test]
fn remove_zero_payout_edge() {
    // n = r - 0 not allowed (strict), but p=1 with b=0: 1*s <= 0 fails
    rem(A_REM).tx(rem_tx(0, 999, 0)).rejects();
    // p=1, s=100_000, r=1000 -> 100_000 <= b*1000 <= 200_000 -> b in [100, 200]
    rem(A_REM).tx(rem_tx(0, 999, 99)).rejects();
    rem(A_REM).tx(rem_tx(0, 999, 100)).accepts();
    rem(A_REM).tx(rem_tx(0, 999, 200)).accepts();
    rem(A_REM).tx(rem_tx(0, 999, 201)).rejects();
    // non-integral ratio: p=3 -> 3*1e5/1000 = 300 exactly; p with fraction needs r not dividing:
    // r=1000,s=99_999? covered via floor test below
}

// ---------- LP add ----------
fn add_tx(m: u64, n0: u64, n1: u64) -> Tx {
    // reserves 1000 / 2000, LP reserve 900_000 at input 2 (current), PREMINT 1_000_000 => s = 100_000
    Tx {
        index: 2,
        inputs: vec![inp(A0, 1000, &[0x31]), inp(A1, 2000, &[0x32]), inp(LP, 900_000, &S)],
        outputs: vec![
            out(A0, n0, &[0x31]),
            out(A1, n1, &[0x32]),
            out(LP, 900_000 - m, &S),
            out(LP, m, &[0x44]),
            Output::fee(1),
        ],
        ..Default::default()
    }
}

#[test]
fn lp_add_boundaries() {
    rem(LP_ADD).tx(add_tx(10_000, 1100, 2200)).accepts();
    // integral ratio: floor-1 also allowed
    rem(LP_ADD).tx(add_tx(9_999, 1100, 2200)).accepts();
    rem(LP_ADD).tx(add_tx(10_001, 1100, 2200)).rejects();
    rem(LP_ADD).tx(add_tx(9_998, 1100, 2200)).rejects();
    // d1 = floor(d0*r1/r0) exactly (strict upper bound)
    rem(LP_ADD).tx(add_tx(10_000, 1100, 2199)).rejects();
    rem(LP_ADD).tx(add_tx(10_000, 1100, 2201)).rejects();
}

#[test]
fn lp_add_nonintegral_floor() {
    // r0=1000, r1=2000, d0=101: m*1000 <= 101*100000 = 10_100_000 -> m=10_100 (integral) ; use d0=1 -> 100_000/1000=100
    // non-integral: d0*s/r0 with d0=7, s=100_000 -> 700 integral. Use PREMINT such that s=99_999:
    // d0=7: 7*99_999 = 699_993 / 1000 = 699.993 -> floor 699; ceil 700 must reject
    // d1 = floor(7*2000/1000) = 14
    let s = |m: u64| {
        let mut t = add_tx(m, 1007, 2014);
        t.inputs[2].amount = 900_000;
        t.outputs[2].amount = 900_000 - m;
        sp(LP_ADD).param("PREMINT", "999999").tx(t)
    };
    s(699).accepts();
    s(700).rejects();
    s(698).rejects();
}

#[test]
fn lp_add_requirements() {
    // l' must be < l; equal or greater rejects
    let mut t = add_tx(0, 1100, 2200);
    t.outputs[2].amount = 900_000;
    rem(LP_ADD).tx(t).rejects();
    let mut t = add_tx(10_000, 1100, 2200);
    t.outputs[2].amount = 900_001;
    rem(LP_ADD).tx(t).rejects();
    // asset / script of output2
    let mut t = add_tx(10_000, 1100, 2200);
    t.outputs[2].asset = A0;
    rem(LP_ADD).tx(t).rejects();
    let mut t = add_tx(10_000, 1100, 2200);
    t.outputs[2].script = OTHER.to_vec();
    rem(LP_ADD).tx(t).rejects();
    // no pool asset/script checks, no depositor output check
    let mut t = add_tx(10_000, 1100, 2200);
    t.outputs[0].asset = [8; 32];
    t.outputs[0].script = vec![0x00, 0x01];
    t.inputs[0].asset = [7; 32];
    t.outputs.remove(3);
    rem(LP_ADD).tx(t).accepts();
    // both reserves zero: strict bound is 0<0 and rejects
    let mut t = add_tx(0, 0, 0);
    t.inputs[0].amount = 0;
    t.inputs[1].amount = 0;
    t.outputs[2].amount = 899_999;
    rem(LP_ADD).tx(t).rejects();
    // no increase guard: n0<r0 wraps d0 hugely; d1*r0 <= d0*r1 holds then fails strictly or m bound
    rem(LP_ADD).tx(add_tx(10_000, 900, 2200)).rejects();
}

// ---------- LP remove ----------
fn lrem_tx(b: u64, u: u64) -> Tx {
    Tx {
        index: 2,
        inputs: vec![inp(A0, 1000, &[0x31]), inp(A1, 1000, &[0x32]), inp(LP, 900_000, &S), inp(LP, u, &[0x62])],
        outputs: vec![out(A0, 1, &[0x1]), out(A1, 1, &[0x2]), out(LP, 900_000 + b, &S), Output::fee(1)],
        ..Default::default()
    }
}

#[test]
fn lp_remove() {
    sp(LP_REM).tx(lrem_tx(10_000, 10_000)).accepts();
    sp(LP_REM).tx(lrem_tx(10_000, 50_000)).accepts();
    sp(LP_REM).tx(lrem_tx(10_000, 9_999)).rejects();
    sp(LP_REM).tx(lrem_tx(1, 1)).accepts();
    // l' == l and l' < l reject
    sp(LP_REM).tx(lrem_tx(0, 5)).rejects();
    let mut t = lrem_tx(10, 100);
    t.outputs[2].amount = 899_999;
    sp(LP_REM).tx(t).rejects();
    // asset / script of output 2
    let mut t = lrem_tx(10, 100);
    t.outputs[2].asset = A0;
    sp(LP_REM).tx(t).rejects();
    let mut t = lrem_tx(10, 100);
    t.outputs[2].script = OTHER.to_vec();
    sp(LP_REM).tx(t).rejects();
    // input3 asset
    let mut t = lrem_tx(10, 100);
    t.inputs[3].asset = A0;
    sp(LP_REM).tx(t).rejects();
    // missing input 3
    let mut t = lrem_tx(10, 100);
    t.inputs.truncate(3);
    sp(LP_REM).tx(t).rejects();
    // no premint cap, no pool checks: PREMINT irrelevant
    sp(LP_REM).param("PREMINT", "1").tx(lrem_tx(10_000, 10_000)).accepts();
}

// ---------- creation ----------
fn create_tx(d0: u64, d1: u64, m: u64, issuance: Option<u64>) -> Tx {
    let mut i0 = Input::default();
    i0.issuance = issuance;
    Tx {
        inputs: vec![i0],
        outputs: vec![
            out(A0, d0, &[0x31]),
            out(A1, d1, &[0x32]),
            out(LP, L.wrapping_sub(m), &[0x33]),
            out(LP, m, &[0x34]),
            Output::fee(1),
        ],
        ..Default::default()
    }
}

#[test]
fn creation() {
    let c = |m: u64, t: Tx| sp(CREATE).witness("M", &m.to_string()).tx(t);
    c(2000, create_tx(1000, 4000, 2000, Some(L))).accepts();
    // strict upper bound: floor-1 rejected
    c(1999, create_tx(1000, 4000, 1999, Some(L))).rejects();
    c(2001, create_tx(1000, 4000, 2001, Some(L))).rejects();
    // non-perfect square: floor(sqrt(2000*3000)) = 2449
    c(2449, create_tx(2000, 3000, 2449, Some(L))).accepts();
    c(2450, create_tx(2000, 3000, 2450, Some(L))).rejects();
    // m = 0 with zero deposit: 0 <= 0 < 1 accepted (no positivity check)
    c(0, create_tx(0, 0, 0, Some(L))).accepts();
    // issuance quantity
    c(2000, create_tx(1000, 4000, 2000, Some(L - 1))).rejects();
    c(2000, create_tx(1000, 4000, 2000, None)).rejects();
    // output2 amount must be L - m
    let mut t = create_tx(1000, 4000, 2000, Some(L));
    t.outputs[2].amount += 1;
    c(2000, t).rejects();
    // output2 asset not checked, scripts not checked, no output3 needed
    let mut t = create_tx(1000, 4000, 2000, Some(L));
    t.outputs[2].asset = A0;
    t.outputs.remove(3);
    c(2000, t).accepts();
    // deposit assets
    let mut t = create_tx(1000, 4000, 2000, Some(L));
    t.outputs[0].asset = A1;
    c(2000, t).rejects();
    let mut t = create_tx(1000, 4000, 2000, Some(L));
    t.outputs[1].asset = A0;
    c(2000, t).rejects();
    // full128 product: d0 = d1 = 2^40, m = 2^40 (product 2^80 does not fit in u64)
    let q = 1u64 << 40;
    c(q, create_tx(q, q, q, Some(L))).accepts();
    // wrapped (m+1): m = u64::MAX makes (m+1)^2 = 0 -> rejected even for max deposits
    let mx = u64::MAX;
    c(mx, create_tx(mx, mx, mx, Some(L))).rejects();
    // missing output 2
    let mut t = create_tx(1000, 4000, 2000, Some(L));
    t.outputs.truncate(2);
    c(2000, t).rejects();
}
