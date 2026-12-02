mod common;
use common::{Input, Output, Spend, Tx};

const CREATE: &str = include_str!("../simf/contract.simf");
const A_SWAP: &str = include_str!("../simf/pool_a_swap.simf");
const B_SWAP: &str = include_str!("../simf/pool_b_swap.simf");
const A_REMOVE: &str = include_str!("../simf/pool_a_remove.simf");
const B_REMOVE: &str = include_str!("../simf/pool_b_remove.simf");
const LP_ADD: &str = include_str!("../simf/lp_add.simf");
const LP_REMOVE: &str = include_str!("../simf/lp_remove.simf");

const L: u64 = 2_000_000_000_000_000;
const AS0: [u8; 32] = [0x11; 32];
const AS1: [u8; 32] = [0x22; 32];
const LP: [u8; 32] = [0x33; 32];
const OTHER: [u8; 32] = [0x44; 32];
const CUR: u8 = 0x51; // script of the executing input
const ELSE: u8 = 0x52;

fn hx(a: [u8; 32]) -> String {
    format!("0x{}", a.iter().map(|b| format!("{b:02x}")).collect::<String>())
}
fn base(src: &'static str) -> Spend<'static> {
    Spend::new(src)
        .param("ASSET0", &hx(AS0))
        .param("ASSET1", &hx(AS1))
        .param("LP_ASSET", &hx(LP))
        .param("FEE_N", "997")
        .param("FEE_D", "1000")
        .param("FEE_F", "3")
        .param("IN_A", "0")
        .param("IN_B", "1")
        .param("IN_LP", "2")
        .param("IN_USER_LP", "3")
        .param("OUT_A", "0")
        .param("OUT_B", "1")
        .param("OUT_LP", "2")
        .param("ISSUANCE_INPUT", "0")
}
fn inp(asset: [u8; 32], amount: u64, script: u8) -> Input {
    Input { asset, amount, script: vec![script], ..Default::default() }
}
fn out(asset: [u8; 32], amount: u64, script: u8) -> Output {
    Output { asset, amount, script: vec![script] }
}
fn tx(index: usize, inputs: Vec<Input>, outputs: Vec<Output>) -> Tx {
    Tx { index, inputs, outputs, ..Default::default() }
}

// ---------- creation ----------
fn create(d0: u64, d1: u64, m: u64, out2: u64, issuance: Option<u64>) -> Tx {
    let mut i0 = inp(OTHER, 1, ELSE);
    i0.issuance = issuance;
    tx(0, vec![i0], vec![out(AS0, d0, 1), out(AS1, d1, 2), out(OTHER, out2, 3)])
}
fn cr(m: u64) -> Spend<'static> { base(CREATE).witness("M", &m.to_string()) }

#[test]
fn creation_accepts_floor_sqrt() {
    cr(2000).tx(create(1000, 4000, 2000, L - 2000, Some(L))).accepts();
    cr(10).tx(create(10, 11, 10, L - 10, Some(L))).accepts();
    // inclusive lower bound at integral root: floor-1 also allowed
    cr(1999).tx(create(1000, 4000, 1999, L - 1999, Some(L))).rejects(); // upper strict
    cr(0).tx(create(0, 0, 0, L, Some(L))).accepts(); // 0 <= 0 < 1: no positivity check
    cr(0).tx(create(1, 0, 0, L, Some(L))).accepts(); // m=0, product 0 < 1; no positivity check
}
#[test]
fn creation_rejects() {
    cr(11).tx(create(10, 11, 11, L - 11, Some(L))).rejects(); // ceil
    cr(2001).tx(create(1000, 4000, 2001, L - 2001, Some(L))).rejects();
    cr(2000).tx(create(1000, 4000, 2000, L - 1999, Some(L))).rejects(); // wrong remainder
    cr(2000).tx(create(1000, 4000, 2000, L - 2000, Some(L - 1))).rejects();
    cr(2000).tx(create(1000, 4000, 2000, L - 2000, None)).rejects();
    // wrong deposit assets
    let mut t = create(1000, 4000, 2000, L - 2000, Some(L));
    t.outputs[0].asset = OTHER;
    cr(2000).tx(t).rejects();
    let mut t = create(1000, 4000, 2000, L - 2000, Some(L));
    t.outputs[1].asset = AS0;
    cr(2000).tx(t).rejects();
    // missing output 2
    let mut t = create(1000, 4000, 2000, L - 2000, Some(L));
    t.outputs.truncate(2);
    cr(2000).tx(t).rejects();
}
#[test]
fn creation_large_full128_and_wrap() {
    // full 128-bit product: 2^40 * 2^40 = 2^80, m = 2^40
    let d = 1u64 << 40;
    cr(d).tx(create(d, d, d, L.wrapping_sub(d), Some(L))).accepts();
    // m = u64::MAX wraps m+1 to 0, so upper bound can never hold
    cr(u64::MAX).tx(create(u64::MAX, u64::MAX, u64::MAX, L.wrapping_sub(u64::MAX), Some(L))).rejects();
    // output 2 amount wraps mod 2^64 when m > L
    let m = L + 5;
    let v = m; // d0*d1 >= m^2 needs d0=d1=m
    cr(m).tx(create(v, v, m, L.wrapping_sub(m), Some(L))).accepts();
    // unrestricted: asset of out2, extra outputs, other inputs
    let mut t = create(1000, 4000, 2000, L - 2000, Some(L));
    t.outputs.push(out(LP, 2000, 9));
    t.inputs.push(inp(OTHER, 5, 8));
    cr(2000).tx(t).accepts();
}

// ---------- swaps ----------
fn swap_tx(index: usize, r0: u64, r1: u64, n0: u64, n1: u64) -> Tx {
    let (s0, s1) = if index == 0 { (CUR, ELSE) } else { (ELSE, CUR) };
    let (o0, o1) = if index == 0 { (CUR, 9) } else { (9, CUR) };
    tx(index, vec![inp(AS0, r0, s0), inp(AS1, r1, s1)], vec![out(AS0, n0, o0), out(AS1, n1, o1), out(OTHER, 7, 7)])
}
#[test]
fn swap_a_boundary() {
    let s = || base(A_SWAP);
    s().tx(swap_tx(0, 1000, 1000, 1100, 910)).accepts();
    s().tx(swap_tx(0, 1000, 1000, 1100, 909)).rejects();
    s().tx(swap_tx(0, 1000, 1000, 500, 3000)).accepts(); // no direction guard
    s().tx(swap_tx(0, 1000, 1000, 1000, 1000)).accepts(); // no-op
}
#[test]
fn swap_a_structure() {
    let s = || base(A_SWAP);
    let mut t = swap_tx(0, 1000, 1000, 1100, 910);
    t.outputs[0].script = vec![9];
    s().tx(t).rejects(); // out0 script must be current
    let mut t = swap_tx(0, 1000, 1000, 1100, 910);
    t.outputs[0].asset = AS1;
    s().tx(t).rejects();
    let mut t = swap_tx(0, 1000, 1000, 1100, 910);
    t.outputs[1].asset = AS0;
    s().tx(t).rejects();
    // out1 script unconstrained, sibling asset unconstrained, no LP input needed
    let mut t = swap_tx(0, 1000, 1000, 1100, 910);
    t.outputs[1].script = vec![CUR];
    t.inputs[1].asset = OTHER;
    s().tx(t).accepts();
    // missing sibling input
    let mut t = swap_tx(0, 1000, 1000, 1100, 910);
    t.inputs.truncate(1);
    s().tx(t).rejects();
}
#[test]
fn swap_a_overflow_checks() {
    let s = || base(A_SWAP);
    // r0*F high limb nonzero
    s().tx(swap_tx(0, 1u64 << 63, 1000, 1000, 1000)).rejects();
    // n0*N high limb nonzero
    s().tx(swap_tx(0, 10, 1000, 1u64 << 63, 1000)).rejects();
    // adding t1 + t2 carries: t1 = r0*3, t2 = n0*997 each < 2^64
    let r0 = (u64::MAX / 3) - 1; // r0*3 < 2^64
    let n0 = u64::MAX / 997; // n0*997 < 2^64, sum carries
    s().tx(swap_tx(0, r0, 1000, n0, 1_000_000)).rejects();
    // r0*D = 1000*r0 high limb nonzero while r0*F fine
    s().tx(swap_tx(0, u64::MAX / 500, 1, 1, 1)).rejects();
}
#[test]
fn swap_a_custom_fee_params() {
    // F is independent of D-N and not verified: F=0 makes the check use only n0*N
    let s = base(A_SWAP).param("FEE_F", "0");
    s.tx(swap_tx(0, 1000, 1000, 1100, 910)).rejects(); // 1096700*910 < 1e9
    let s = base(A_SWAP).param("FEE_F", "0");
    s.tx(swap_tx(0, 1000, 1000, 1100, 920)).accepts(); // 1096700*920 >= 1e9
}
#[test]
fn swap_b_boundary_and_structure() {
    let s = || base(B_SWAP);
    s().tx(swap_tx(1, 1000, 1000, 910, 1100)).accepts();
    s().tx(swap_tx(1, 1000, 1000, 909, 1100)).rejects();
    s().tx(swap_tx(1, 1000, 1000, 3000, 500)).accepts();
    let mut t = swap_tx(1, 1000, 1000, 910, 1100);
    t.outputs[1].script = vec![9];
    s().tx(t).rejects();
    let mut t = swap_tx(1, 1000, 1000, 910, 1100);
    t.outputs[0].script = vec![CUR]; // out0 script unconstrained
    t.outputs[0].asset = AS0;
    s().tx(t).accepts();
    let mut t = swap_tx(1, 1000, 1000, 910, 1100);
    t.outputs[1].asset = OTHER;
    s().tx(t).rejects();
    let mut t = swap_tx(1, 1000, 1000, 910, 1100);
    t.outputs[0].asset = OTHER;
    s().tx(t).rejects();
    s().tx(swap_tx(1, 1u64 << 63, 1000, 1000, 1000)).rejects(); // r1 = current? current is idx1
    s().tx(swap_tx(1, 1000, 1u64 << 63, 1000, 1000)).rejects();
}

// ---------- removals ----------
const LRES: u64 = 1_999_900_000_000_000; // s = 1e11
fn rem_tx(index: usize, r0: u64, r1: u64, n0: u64, n1: u64, b: u64) -> Tx {
    let mut ins = vec![inp(AS0, r0, ELSE), inp(AS1, r1, ELSE), inp(LP, LRES, 5), inp(LP, 50_000_000_000, 6)];
    ins[index].script = vec![CUR];
    let (o0, o1) = if index == 0 { (CUR, 9) } else { (9, CUR) };
    tx(index, ins, vec![out(AS0, n0, o0), out(AS1, n1, o1), out(LP, LRES + b, 5)])
}
#[test]
fn remove_a_accepts_and_boundaries() {
    let s = || base(A_REMOVE);
    let b = 10_550_000_000u64; // b*r0/s = 105.5
    s().tx(rem_tx(0, 1000, 2000, 895, 2000, b)).accepts(); // p0=105
    s().tx(rem_tx(0, 1000, 2000, 894, 2000, b)).rejects(); // p0=106 (ceil)
    s().tx(rem_tx(0, 1000, 2000, 896, 2000, b)).rejects(); // p0=104 (floor-1, nonintegral)
    let b = 10_000_000_000u64; // exactly 100
    s().tx(rem_tx(0, 1000, 2000, 900, 2000, b)).accepts();
    s().tx(rem_tx(0, 1000, 2000, 901, 2000, b)).accepts(); // floor-1 when integral
    s().tx(rem_tx(0, 1000, 2000, 899, 2000, b)).rejects();
    s().tx(rem_tx(0, 1000, 2000, 902, 2000, b)).rejects();
}
#[test]
fn remove_a_rejections() {
    let s = || base(A_REMOVE);
    let b = 10_000_000_000u64;
    s().tx(rem_tx(0, 1000, 2000, 1000, 2000, 0)).rejects(); // n0 < r0 strict
    s().tx(rem_tx(0, 1000, 2000, 1001, 2000, 0)).rejects();
    let mut t = rem_tx(0, 1000, 2000, 900, 2000, b);
    t.inputs[3].asset = OTHER;
    s().tx(t).rejects();
    let mut t = rem_tx(0, 1000, 2000, 900, 2000, b);
    t.outputs[0].script = vec![9];
    s().tx(t).rejects();
    let mut t = rem_tx(0, 1000, 2000, 900, 2000, b);
    t.outputs[1].asset = OTHER;
    s().tx(t).rejects();
    let mut t = rem_tx(0, 1000, 2000, 900, 2000, b);
    t.outputs[0].asset = AS1;
    s().tx(t).rejects();
    let mut t = rem_tx(0, 1000, 2000, 900, 2000, b);
    t.inputs.truncate(3);
    s().tx(t).rejects(); // input3 missing
    // unconstrained: user LP amount, LP reserve asset/script, out2 asset/script, sibling reserve, payouts
    let mut t = rem_tx(0, 1000, 2000, 900, 7, b);
    t.inputs[3].amount = 0;
    t.inputs[2].asset = OTHER;
    t.outputs[2].asset = OTHER;
    t.outputs[2].script = vec![0x77];
    t.outputs[1].script = vec![0x78];
    s().tx(t).accepts();
    // LP wrap: l' < l makes b wrap; b*r0 huge so nothing satisfies
    s().tx(rem_tx(0, 1000, 2000, 900, 2000, 0).clone()).rejects();
}
#[test]
fn remove_b_mirror() {
    let s = || base(B_REMOVE);
    let b = 10_550_000_000u64;
    s().tx(rem_tx(1, 2000, 1000, 2000, 895, b)).accepts();
    s().tx(rem_tx(1, 2000, 1000, 2000, 894, b)).rejects();
    s().tx(rem_tx(1, 2000, 1000, 2000, 896, b)).rejects();
    s().tx(rem_tx(1, 2000, 1000, 2000, 1000, 0)).rejects();
    let b = 10_000_000_000u64;
    s().tx(rem_tx(1, 2000, 1000, 2000, 901, b)).accepts();
    let mut t = rem_tx(1, 2000, 1000, 2000, 900, b);
    t.outputs[1].script = vec![9];
    s().tx(t).rejects();
    let mut t = rem_tx(1, 2000, 1000, 2000, 900, b);
    t.outputs[0].script = vec![9]; // out0 script unconstrained
    s().tx(t).accepts();
    let mut t = rem_tx(1, 2000, 1000, 2000, 900, b);
    t.inputs[3].asset = OTHER;
    s().tx(t).rejects();
    let mut t = rem_tx(1, 2000, 1000, 2000, 900, b);
    t.outputs[0].asset = OTHER;
    s().tx(t).rejects();
    let mut t = rem_tx(1, 2000, 1000, 2000, 900, b);
    t.inputs.remove(0); // input0 (sibling r0) missing -> index shifts, so keep a filler
    t.index = 0;
    s().tx(t).rejects();
}

// ---------- LP reserve add ----------
const LADD: u64 = 1_999_000_000_000_000; // s = 1e12
fn add_tx(r0: u64, r1: u64, n0: u64, n1: u64, l2: u64) -> Tx {
    tx(
        2,
        vec![inp(AS0, r0, ELSE), inp(AS1, r1, ELSE), inp(LP, LADD, CUR)],
        vec![out(AS0, n0, 8), out(AS1, n1, 9), out(LP, l2, CUR), out(LP, 1, 4)],
    )
}
#[test]
fn lp_add_accepts_and_boundaries() {
    let s = || base(LP_ADD);
    // r0=3000 r1=6000, d0=100 d1=200, d0*s/r0 = 33_333_333_333.33
    let m = 33_333_333_333u64;
    s().tx(add_tx(3000, 6000, 3100, 6200, LADD - m)).accepts();
    s().tx(add_tx(3000, 6000, 3100, 6200, LADD - m - 1)).rejects(); // ceil
    s().tx(add_tx(3000, 6000, 3100, 6200, LADD - m + 1)).rejects(); // floor-1 nonintegral
    // integral: r0=1000 r1=2000 d0=100 d1=200 -> m=1e11, also 1e11-1
    s().tx(add_tx(1000, 2000, 1100, 2200, LADD - 100_000_000_000)).accepts();
    s().tx(add_tx(1000, 2000, 1100, 2200, LADD - 99_999_999_999)).accepts();
    s().tx(add_tx(1000, 2000, 1100, 2200, LADD - 100_000_000_001)).rejects();
    s().tx(add_tx(1000, 2000, 1100, 2200, LADD - 99_999_999_998)).rejects();
}
#[test]
fn lp_add_ratio_and_structure() {
    let s = || base(LP_ADD);
    let m = 33_333_333_333u64;
    // d1 floor(d0*r1/r0) accepted, d1 too big/too small rejected
    s().tx(add_tx(3000, 6000, 3100, 6200, LADD - m)).accepts();
    s().tx(add_tx(3000, 6000, 3100, 6201, LADD - m)).rejects();
    s().tx(add_tx(3000, 6000, 3100, 6199, LADD - m)).rejects();
    // non-proportional-but-floor: r0=3 r1=7 d0=2 -> d1 = floor(14/3)=4, 5 rejected, 3 rejected
    s().tx(add_tx(3, 7, 5, 11, LADD - 1)).rejects(); // m*r0 <= d0*s: 3 <= 2e12 and upper fails
    // l' >= l rejected
    s().tx(add_tx(3000, 6000, 3100, 6200, LADD)).rejects();
    s().tx(add_tx(3000, 6000, 3100, 6200, LADD + 1)).rejects();
    let mut t = add_tx(3000, 6000, 3100, 6200, LADD - m);
    t.outputs[2].asset = OTHER;
    s().tx(t).rejects();
    let mut t = add_tx(3000, 6000, 3100, 6200, LADD - m);
    t.outputs[2].script = vec![9];
    s().tx(t).rejects();
    // pool assets/scripts, depositor LP output, extra outputs unchecked
    let mut t = add_tx(3000, 6000, 3100, 6200, LADD - m);
    t.outputs[0].asset = OTHER;
    t.outputs[1].asset = OTHER;
    t.outputs.truncate(3);
    t.inputs[0].asset = OTHER;
    s().tx(t).accepts();
    // empty pool: r0=r1=0, d0=d1=0 -> 0 <= 0 < 0 rejects
    s().tx(add_tx(0, 0, 0, 0, LADD - 1)).rejects();
    // n0 < r0 wraps: d0 huge; ratio fails here
    s().tx(add_tx(3000, 6000, 2900, 5800, LADD - m)).rejects();
}

// ---------- LP reserve remove ----------
fn lrem(l2: u64, user_asset: [u8; 32], u: u64) -> Tx {
    tx(
        2,
        vec![inp(AS0, 1, ELSE), inp(AS1, 1, ELSE), inp(LP, LRES, CUR), inp(user_asset, u, 6)],
        vec![out(AS0, 1, 8), out(AS1, 1, 9), out(LP, l2, CUR)],
    )
}
#[test]
fn lp_remove_cases() {
    let s = || base(LP_REMOVE);
    let b = 1_000_000_000u64;
    s().tx(lrem(LRES + b, LP, b)).accepts();
    s().tx(lrem(LRES + b, LP, b + 5)).accepts(); // change
    s().tx(lrem(LRES + b, LP, b - 1)).rejects();
    s().tx(lrem(LRES + b, OTHER, b)).rejects();
    s().tx(lrem(LRES, LP, b)).rejects(); // l' == l
    s().tx(lrem(LRES - 1, LP, b)).rejects();
    s().tx(lrem(LRES + 1, LP, 1)).accepts();
    s().tx(lrem(LRES + b, LP, 0)).rejects();
    // exceeds premint is not capped
    s().tx(lrem(u64::MAX, LP, u64::MAX - LRES)).accepts();
    let mut t = lrem(LRES + b, LP, b);
    t.outputs[2].asset = OTHER;
    s().tx(t).rejects();
    let mut t = lrem(LRES + b, LP, b);
    t.outputs[2].script = vec![9];
    s().tx(t).rejects();
    let mut t = lrem(LRES + b, LP, b);
    t.inputs.truncate(3);
    s().tx(t).rejects();
    // pool inputs/outputs ignored
    let mut t = lrem(LRES + b, LP, b);
    t.outputs.truncate(3);
    t.inputs[0].asset = OTHER;
    s().tx(t).accepts();
}
