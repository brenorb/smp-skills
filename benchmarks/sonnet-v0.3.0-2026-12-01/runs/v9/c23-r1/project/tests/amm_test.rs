mod common;
use common::{Input, Output, Spend, Tx};

const CREATE: &str = include_str!("../simf/contract.simf");
const SWAP_A: &str = include_str!("../simf/pool_a_swap.simf");
const SWAP_B: &str = include_str!("../simf/pool_b_swap.simf");
const REMOVE_A: &str = include_str!("../simf/pool_a_remove.simf");
const REMOVE_B: &str = include_str!("../simf/pool_b_remove.simf");
const LP_ADD: &str = include_str!("../simf/lp_add.simf");
const LP_REMOVE: &str = include_str!("../simf/lp_remove.simf");

const L: u64 = 2_000_000_000_000_000;
const A0: [u8; 32] = [0xa0; 32];
const A1: [u8; 32] = [0xb0; 32];
const LP: [u8; 32] = [0xc0; 32];
const OTHER: [u8; 32] = [0xdd; 32];
const POOL_A: [u8; 3] = [0x51, 0x01, 0xaa];
const POOL_B: [u8; 3] = [0x51, 0x01, 0xbb];
const POOL_LP: [u8; 3] = [0x51, 0x01, 0xcc];

fn lit(b: [u8; 32]) -> String {
    format!("0x{}", hex::encode(b))
}

fn positions<'a>(mut s: Spend<'a>, names: &[&str]) -> Spend<'a> {
    for n in names {
        let v = match *n {
            "IN_A" => "0",
            "IN_B" => "1",
            "IN_LP" => "2",
            "IN_USER_LP" => "3",
            "OUT_A" => "0",
            "OUT_B" => "1",
            "OUT_LP" => "2",
            _ => unreachable!(),
        };
        s = s.param(n, v);
    }
    s
}

fn inp(asset: [u8; 32], amount: u64, script: &[u8]) -> Input {
    Input { asset, amount, script: script.to_vec(), txid: [amount as u8 ^ 0x5a; 32], vout: amount as u32, ..Default::default() }
}
fn out(asset: [u8; 32], amount: u64, script: &[u8]) -> Output {
    Output { asset, amount, script: script.to_vec() }
}

// ---------------------------------------------------------------- creation

fn create<'a>(m: u64) -> Spend<'a> {
    let s = Spend::new(CREATE).param("ASSET0", &lit(A0)).param("ASSET1", &lit(A1)).witness("M", &m.to_string());
    positions(s, &["OUT_A", "OUT_B", "OUT_LP"])
}

fn create_tx(d0: u64, d1: u64, lp_left: u64, issuance: Option<u64>) -> Tx {
    Tx {
        inputs: vec![Input { issuance, ..Default::default() }],
        outputs: vec![
            out(A0, d0, &POOL_A),
            out(A1, d1, &POOL_B),
            out(OTHER, lp_left, &POOL_LP),
            out(LP, 200, &[0x53]),
            Output::fee(1_000),
        ],
        ..Default::default()
    }
}

#[test]
fn creation_accepts_floor_sqrt() {
    create(200).tx(create_tx(100, 400, L - 200, Some(L))).accepts();
    // nonsquare product 40001 still floors to 200
    create(200).tx(create_tx(40001, 1, L - 200, Some(L))).accepts();
    // m = 0 with zero deposits is not excluded (no positivity check)
    create(0).tx(create_tx(0, 0, L, Some(L))).accepts();
}

#[test]
fn creation_rejects_wrong_m() {
    create(199).tx(create_tx(100, 400, L - 199, Some(L))).rejects();
    create(201).tx(create_tx(100, 400, L - 201, Some(L))).rejects();
    // m = 2^64-1 makes (m+1) wrap to 0 so the strict upper bound is impossible
    create(u64::MAX).tx(create_tx(u64::MAX, u64::MAX, L.wrapping_sub(u64::MAX), Some(L))).rejects();
}

#[test]
fn creation_lp_remainder_wraps() {
    // m > L: output2 amount must be (L - m) mod 2^64
    let m = 3_000_000_000_000_000u64;
    create(m).tx(create_tx(m, m, L.wrapping_sub(m), Some(L))).accepts();
}

#[test]
fn creation_rejects_each_requirement() {
    create(200).tx(create_tx(100, 400, L - 201, Some(L))).rejects(); // output2 amount
    create(200).tx(create_tx(100, 400, L - 200, Some(L - 1))).rejects(); // issuance amount
    create(200).tx(create_tx(100, 400, L - 200, None)).rejects(); // no issuance
    let mut t = create_tx(100, 400, L - 200, Some(L));
    t.outputs[0].asset = OTHER;
    create(200).tx(t).rejects(); // output0 asset
    let mut t = create_tx(100, 400, L - 200, Some(L));
    t.outputs[1].asset = A0;
    create(200).tx(t).rejects(); // output1 asset
    let mut t = create_tx(100, 400, L - 200, Some(L));
    t.outputs.truncate(2);
    create(200).tx(t).rejects(); // missing output2
}

#[test]
fn creation_ignores_unrestricted_fields() {
    let mut t = create_tx(100, 400, L - 200, Some(L));
    t.outputs[0].script = vec![0x6a];
    t.outputs[2].asset = A0;
    t.outputs.remove(3); // no creator LP output
    create(200).tx(t).accepts();
}

// ---------------------------------------------------------------- swaps

fn swap_a<'a>(n: u64, d: u64, f: u64) -> Spend<'a> {
    let s = Spend::new(SWAP_A)
        .param("ASSET0", &lit(A0))
        .param("ASSET1", &lit(A1))
        .param("FEE_NUM", &n.to_string())
        .param("FEE_DEN", &d.to_string())
        .param("FEE_DIFF", &f.to_string());
    positions(s, &["IN_B", "OUT_A", "OUT_B"])
}
fn swap_b<'a>(n: u64, d: u64, f: u64) -> Spend<'a> {
    let s = Spend::new(SWAP_B)
        .param("ASSET0", &lit(A0))
        .param("ASSET1", &lit(A1))
        .param("FEE_NUM", &n.to_string())
        .param("FEE_DEN", &d.to_string())
        .param("FEE_DIFF", &f.to_string());
    positions(s, &["IN_A", "OUT_A", "OUT_B"])
}

fn swap_tx(index: usize, r0: u64, r1: u64, n0: u64, n1: u64) -> Tx {
    Tx {
        inputs: vec![inp(A0, r0, &POOL_A), inp(A1, r1, &POOL_B), inp(OTHER, 5_000, &[0x51])],
        outputs: vec![out(A0, n0, &POOL_A), out(A1, n1, &POOL_B), out(A1, 90, &[0x53]), Output::fee(1_000)],
        index,
        ..Default::default()
    }
}

#[test]
fn swap_a_accepts_at_boundary() {
    // 100 A in, floor(1000*100*997/(1000*1000+100*997)) = 90 B out
    swap_a(997, 1000, 3).tx(swap_tx(0, 1000, 1000, 1100, 910)).accepts();
    // no direction guard: A out / B in is checked by the same inequality
    swap_a(997, 1000, 3).tx(swap_tx(0, 1000, 1000, 910, 1100)).accepts();
}

#[test]
fn swap_a_rejects() {
    swap_a(997, 1000, 3).tx(swap_tx(0, 1000, 1000, 1100, 909)).rejects(); // invariant
    let mut t = swap_tx(0, 1000, 1000, 1100, 910);
    t.outputs[0].script = POOL_B.to_vec();
    swap_a(997, 1000, 3).tx(t).rejects(); // output0 script
    let mut t = swap_tx(0, 1000, 1000, 1100, 910);
    t.outputs[0].asset = OTHER;
    swap_a(997, 1000, 3).tx(t).rejects(); // output0 asset
    let mut t = swap_tx(0, 1000, 1000, 1100, 910);
    t.outputs[1].asset = A0;
    swap_a(997, 1000, 3).tx(t).rejects(); // output1 asset
    let mut t = swap_tx(0, 1000, 1000, 1100, 910);
    t.inputs.truncate(1);
    swap_a(997, 1000, 3).tx(t).rejects(); // missing input1
}

#[test]
fn swap_a_ignores_output1_script_and_sibling_asset() {
    let mut t = swap_tx(0, 1000, 1000, 1100, 910);
    t.outputs[1].script = vec![0x6a];
    t.inputs[1].asset = OTHER;
    swap_a(997, 1000, 3).tx(t).accepts();
}

#[test]
fn swap_fee_helper_rejects_high_limb_and_carry() {
    // D = 1 keeps the right side tiny so only the overflow checks can reject.
    let f = 1u64 << 54;
    swap_a(1 << 40, 1, f).tx(swap_tx(0, 1000, 1000, 1100, 1000)).accepts();
    // t1 + t2 carries (each product fits in 64 bits)
    swap_a(1 << 50, 1, f).tx(swap_tx(0, 1000, 1000, 1100, 1000)).rejects();
    // t1 = r0 * F has nonzero high limb
    swap_a(1, 1, 1 << 60).tx(swap_tx(0, 1000, 1000, 1100, 1000)).rejects();
    // t2 = n0 * N has nonzero high limb
    swap_a(1 << 60, 1, 1).tx(swap_tx(0, 1000, 1000, 1100, 1000)).rejects();
    // t3 = r0 * D has nonzero high limb
    swap_a(1, 1 << 60, 1).tx(swap_tx(0, 1000, 1000, 1100, 1000)).rejects();
    // B predicate uses the same helper
    swap_b(1 << 50, 1, f).tx(swap_tx(1, 1000, 1000, 1000, 1100)).rejects();
    swap_b(1 << 40, 1, f).tx(swap_tx(1, 1000, 1000, 1000, 1100)).accepts();
}

#[test]
fn swap_b_mirror() {
    swap_b(997, 1000, 3).tx(swap_tx(1, 1000, 1000, 910, 1100)).accepts();
    swap_b(997, 1000, 3).tx(swap_tx(1, 1000, 1000, 909, 1100)).rejects();
    let mut t = swap_tx(1, 1000, 1000, 910, 1100);
    t.outputs[1].script = POOL_A.to_vec();
    swap_b(997, 1000, 3).tx(t).rejects(); // output1 script
    let mut t = swap_tx(1, 1000, 1000, 910, 1100);
    t.outputs[0].script = vec![0x6a];
    swap_b(997, 1000, 3).tx(t).accepts(); // output0 script unrestricted
    let mut t = swap_tx(1, 1000, 1000, 910, 1100);
    t.outputs[0].asset = A1;
    swap_b(997, 1000, 3).tx(t).rejects(); // output0 asset
}

// ---------------------------------------------------------------- removals

fn remove<'a>(src: &str, sibling: &str) -> Spend<'a> {
    let s = Spend::new(src).param("ASSET0", &lit(A0)).param("ASSET1", &lit(A1)).param("LP_ASSET", &lit(LP));
    positions(s, &[sibling, "IN_LP", "IN_USER_LP", "OUT_A", "OUT_B", "OUT_LP"])
}

/// s = L - l = supply; b LP returned.
fn remove_tx(index: usize, r0: u64, r1: u64, n0: u64, n1: u64, s: u64, b: u64) -> Tx {
    let l = L - s;
    Tx {
        inputs: vec![
            inp(A0, r0, &POOL_A),
            inp(A1, r1, &POOL_B),
            inp(LP, l, &POOL_LP),
            inp(LP, 7, &[0x54]), // user LP: amount not inspected by pool removal
        ],
        outputs: vec![
            out(A0, n0, &POOL_A),
            out(A1, n1, &POOL_B),
            out(LP, l.wrapping_add(b), &POOL_LP),
            out(A0, r0 - n0, &[0x55]),
            Output::fee(1_000),
        ],
        index,
        ..Default::default()
    }
}

#[test]
fn remove_a_bounds() {
    // integral ratio b*r0/s = 100: floor and floor-1 allowed
    remove(REMOVE_A, "IN_B").tx(remove_tx(0, 1000, 2000, 900, 1800, 1000, 100)).accepts();
    remove(REMOVE_A, "IN_B").tx(remove_tx(0, 1000, 2000, 901, 1800, 1000, 100)).accepts();
    remove(REMOVE_A, "IN_B").tx(remove_tx(0, 1000, 2000, 899, 1800, 1000, 100)).rejects();
    // nonintegral 100*1000/3000 = 33.3: only 33
    remove(REMOVE_A, "IN_B").tx(remove_tx(0, 1000, 2000, 967, 2000, 3000, 100)).accepts();
    remove(REMOVE_A, "IN_B").tx(remove_tx(0, 1000, 2000, 966, 2000, 3000, 100)).rejects();
    remove(REMOVE_A, "IN_B").tx(remove_tx(0, 1000, 2000, 968, 2000, 3000, 100)).rejects();
}

#[test]
fn remove_a_rejects_each_requirement() {
    let ok = || remove_tx(0, 1000, 2000, 900, 1800, 1000, 100);
    // strict n0 < r0 (b = 0, p = 0 otherwise satisfies the bounds)
    remove(REMOVE_A, "IN_B").tx(remove_tx(0, 1000, 2000, 1000, 2000, 1000, 0)).rejects();
    let mut t = ok();
    t.inputs[3].asset = OTHER;
    remove(REMOVE_A, "IN_B").tx(t).rejects(); // input3 asset
    let mut t = ok();
    t.outputs[0].script = POOL_B.to_vec();
    remove(REMOVE_A, "IN_B").tx(t).rejects(); // output0 script
    let mut t = ok();
    t.outputs[0].asset = A1;
    remove(REMOVE_A, "IN_B").tx(t).rejects(); // output0 asset
    let mut t = ok();
    t.outputs[1].asset = A0;
    remove(REMOVE_A, "IN_B").tx(t).rejects(); // output1 asset
    let mut t = ok();
    t.inputs.truncate(3);
    remove(REMOVE_A, "IN_B").tx(t).rejects(); // missing input3
}

#[test]
fn remove_a_ignores_unrestricted_fields() {
    let mut t = remove_tx(0, 1000, 2000, 900, 1800, 1000, 100);
    t.outputs[2].asset = OTHER; // LP reserve output asset/script not checked here
    t.outputs[2].script = vec![0x6a];
    t.outputs[1].script = vec![0x6a];
    t.outputs.truncate(3); // no payout output
    t.inputs[3].amount = 0; // user LP amount not inspected
    remove(REMOVE_A, "IN_B").tx(t).accepts();
}

#[test]
fn remove_b_mirror() {
    remove(REMOVE_B, "IN_A").tx(remove_tx(1, 1000, 2000, 900, 1800, 1000, 100)).accepts();
    remove(REMOVE_B, "IN_A").tx(remove_tx(1, 1000, 2000, 900, 1801, 1000, 100)).accepts(); // floor-1 (p1=199)
    remove(REMOVE_B, "IN_A").tx(remove_tx(1, 1000, 2000, 900, 1799, 1000, 100)).rejects();
    remove(REMOVE_B, "IN_A").tx(remove_tx(1, 1000, 2000, 1000, 2000, 1000, 0)).rejects(); // strict
    let mut t = remove_tx(1, 1000, 2000, 900, 1800, 1000, 100);
    t.outputs[1].script = POOL_A.to_vec();
    remove(REMOVE_B, "IN_A").tx(t).rejects(); // output1 script
    let mut t = remove_tx(1, 1000, 2000, 900, 1800, 1000, 100);
    t.inputs[3].asset = A1;
    remove(REMOVE_B, "IN_A").tx(t).rejects(); // input3 asset
    let mut t = remove_tx(1, 1000, 2000, 900, 1800, 1000, 100);
    t.outputs[0].script = vec![0x6a];
    remove(REMOVE_B, "IN_A").tx(t).accepts(); // output0 script unrestricted
}

// ---------------------------------------------------------------- LP reserve add

fn lp_add<'a>() -> Spend<'a> {
    let s = Spend::new(LP_ADD).param("LP_ASSET", &lit(LP));
    positions(s, &["IN_A", "IN_B", "OUT_A", "OUT_B", "OUT_LP"])
}

fn add_tx(r0: u64, r1: u64, d0: u64, d1: u64, s: u64, m: u64) -> Tx {
    let l = L - s;
    Tx {
        inputs: vec![inp(A0, r0, &POOL_A), inp(A1, r1, &POOL_B), inp(LP, l, &POOL_LP), inp(A0, 50_000, &[0x51])],
        outputs: vec![
            out(A0, r0.wrapping_add(d0), &POOL_A),
            out(A1, r1.wrapping_add(d1), &POOL_B),
            out(LP, l.wrapping_sub(m), &POOL_LP),
            out(LP, m, &[0x56]),
            Output::fee(1_000),
        ],
        index: 2,
        ..Default::default()
    }
}

#[test]
fn lp_add_accepts() {
    lp_add().tx(add_tx(1000, 2000, 100, 200, 1000, 100)).accepts();
    lp_add().tx(add_tx(1000, 2000, 100, 200, 1000, 99)).accepts(); // integral: floor-1
    // nonintegral mint 100*1000/3000 = 33.3
    lp_add().tx(add_tx(3000, 3000, 100, 100, 1000, 33)).accepts();
    // deposit ratio floor: d1 = floor(101*2000/1000)... use r1=1500: floor(100*1500/1000)=150
    lp_add().tx(add_tx(1000, 1500, 101, 151, 1000, 101)).accepts();
}

#[test]
fn lp_add_rejects() {
    lp_add().tx(add_tx(1000, 2000, 100, 199, 1000, 100)).rejects(); // d1 too small
    lp_add().tx(add_tx(1000, 2000, 100, 201, 1000, 100)).rejects(); // d1 too large
    lp_add().tx(add_tx(1000, 2000, 100, 200, 1000, 101)).rejects(); // m too large
    lp_add().tx(add_tx(1000, 2000, 100, 200, 1000, 98)).rejects(); // m too small
    lp_add().tx(add_tx(3000, 3000, 100, 100, 1000, 34)).rejects(); // ceil not allowed
    lp_add().tx(add_tx(3000, 3000, 100, 100, 1000, 32)).rejects();
    lp_add().tx(add_tx(1000, 2000, 0, 0, 1000, 0)).rejects(); // m must be > 0
    lp_add().tx(add_tx(0, 0, 100, 100, 1000, 1)).rejects(); // empty pool: 0 < 0
    let mut t = add_tx(1000, 2000, 100, 200, 1000, 100);
    t.outputs[2].asset = OTHER;
    lp_add().tx(t).rejects(); // output2 asset
    let mut t = add_tx(1000, 2000, 100, 200, 1000, 100);
    t.outputs[2].script = POOL_A.to_vec();
    lp_add().tx(t).rejects(); // output2 script
}

#[test]
fn lp_add_ignores_pool_assets_scripts_and_depositor_output() {
    let mut t = add_tx(1000, 2000, 100, 200, 1000, 100);
    t.inputs[0].asset = OTHER;
    t.outputs[1].asset = OTHER;
    t.outputs[0].script = vec![0x6a];
    t.outputs.truncate(3);
    lp_add().tx(t).accepts();
}

#[test]
fn lp_add_deposits_wrap() {
    // n0 < r0 gives d0 = n0 - r0 mod 2^64 (wrapping, not rejected by a guard)
    // With r0 = 1, r1 = 0: d1*1 <= d0*0 = 0 < (d1+1)*1 requires d1 = 0; mint bound m*1 <= d0*s <= (m+1)
    // choose s = 0 (l = L): need m*1 <= 0, impossible for m>0, so pick r0 = 2^63, d0 = 2^63 wraps n0 to 0.
    let r0 = 1u64 << 63;
    let t = add_tx(r0, 0, 1u64 << 63, 0, 2, 2); // n0 = 0 (wrapped); d0*s = 2^64 = (m)*r0 with m = 2
    lp_add().tx(t).accepts();
}

// ---------------------------------------------------------------- LP reserve remove

fn lp_remove<'a>() -> Spend<'a> {
    let s = Spend::new(LP_REMOVE).param("LP_ASSET", &lit(LP));
    positions(s, &["IN_USER_LP", "OUT_LP"])
}

fn lpr_tx(l: u64, l_new: u64, u: u64) -> Tx {
    Tx {
        inputs: vec![inp(A0, 1000, &POOL_A), inp(A1, 1000, &POOL_B), inp(LP, l, &POOL_LP), inp(LP, u, &[0x57])],
        outputs: vec![out(A0, 900, &POOL_A), out(A1, 900, &POOL_B), out(LP, l_new, &POOL_LP), Output::fee(1_000)],
        index: 2,
        ..Default::default()
    }
}

#[test]
fn lp_remove_checks() {
    lp_remove().tx(lpr_tx(1000, 1100, 100)).accepts();
    lp_remove().tx(lpr_tx(1000, 1100, 500)).accepts(); // extra LP may go elsewhere
    lp_remove().tx(lpr_tx(L, L + 1_000_000, 1_000_000)).accepts(); // no premint cap
    lp_remove().tx(lpr_tx(1000, 1100, 99)).rejects(); // b > u
    lp_remove().tx(lpr_tx(1000, 1000, 100)).rejects(); // strict increase
    lp_remove().tx(lpr_tx(1000, 999, 100)).rejects();
    let mut t = lpr_tx(1000, 1100, 100);
    t.inputs[3].asset = OTHER;
    lp_remove().tx(t).rejects(); // input3 asset
    let mut t = lpr_tx(1000, 1100, 100);
    t.outputs[2].asset = OTHER;
    lp_remove().tx(t).rejects(); // output2 asset
    let mut t = lpr_tx(1000, 1100, 100);
    t.outputs[2].script = POOL_B.to_vec();
    lp_remove().tx(t).rejects(); // output2 script
    let mut t = lpr_tx(1000, 1100, 100);
    t.inputs.truncate(3);
    lp_remove().tx(t).rejects(); // missing input3
}
