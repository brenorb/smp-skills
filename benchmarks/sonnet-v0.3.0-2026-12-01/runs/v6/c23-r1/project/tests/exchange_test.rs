mod common;
use common::{Input, Output, Spend, Tx};

const CREATE: &str = include_str!("../simf/contract.simf");
const SWAP_A: &str = include_str!("../simf/swap_a.simf");
const SWAP_B: &str = include_str!("../simf/swap_b.simf");
const REM_A: &str = include_str!("../simf/remove_a.simf");
const REM_B: &str = include_str!("../simf/remove_b.simf");
const LP_ADD: &str = include_str!("../simf/lp_add.simf");
const LP_REM: &str = include_str!("../simf/lp_remove.simf");

const L: u64 = 2_000_000_000_000_000;
const A0: [u8; 32] = [0x11; 32];
const A1: [u8; 32] = [0x22; 32];
const LP: [u8; 32] = [0x33; 32];
const OTHER: [u8; 32] = [0x44; 32];
const S: u8 = 0x51;
const BAD: u8 = 0x52;

fn hexa(a: [u8; 32]) -> String { format!("0x{}", hex::encode(a)) }

fn sp(src: &str) -> Spend<'_> { sp_fee(src, 997, 1000, 3) }
fn sp_fee(src: &str, n: u64, d: u64, f: u64) -> Spend<'_> {
    Spend::new(src)
        .param("ASSET0", &hexa(A0))
        .param("ASSET1", &hexa(A1))
        .param("LP_ASSET", &hexa(LP))
        .param("PREMINT", &L.to_string())
        .param("N", &n.to_string())
        .param("D", &d.to_string())
        .param("F", &f.to_string())
        .param("IN_A", "0")
        .param("IN_B", "1")
        .param("IN_LP", "2")
        .param("IN_USER_LP", "3")
        .param("OUT_A", "0")
        .param("OUT_B", "1")
        .param("OUT_LP", "2")
        .param("IN_ISSUANCE", "0")
}

fn input(asset: [u8; 32], amount: u64) -> Input { Input { asset, amount, script: vec![S], ..Default::default() } }
fn output(asset: [u8; 32], amount: u64) -> Output { Output { asset, amount, script: vec![S] } }

/// inputs: A reserve, B reserve, LP reserve, user LP; outputs: A, B, LP reserve
fn tx(index: usize, ins: [u64; 4], outs: [u64; 3]) -> Tx {
    Tx {
        inputs: vec![input(A0, ins[0]), input(A1, ins[1]), input(LP, ins[2]), input(LP, ins[3])],
        outputs: vec![output(A0, outs[0]), output(A1, outs[1]), output(LP, outs[2])],
        index,
        ..Default::default()
    }
}

// ---------------- swaps ----------------

fn swap_a_tx(n0: u64, n1: u64) -> Tx { tx(0, [1000, 1000, 5, 5], [n0, n1, 5]) }
fn swap_b_tx(n0: u64, n1: u64) -> Tx { tx(1, [1000, 1000, 5, 5], [n0, n1, 5]) }

#[test]
fn swap_a_boundary() {
    sp(SWAP_A).tx(swap_a_tx(1100, 910)).accepts();
    sp(SWAP_A).tx(swap_a_tx(1100, 5000)).accepts();
    sp(SWAP_A).tx(swap_a_tx(1100, 909)).rejects();
    // no direction guard: reserve may shrink on the other side as long as invariant holds
    sp(SWAP_A).tx(swap_a_tx(1000, 1000)).accepts();
    sp(SWAP_A).tx(swap_a_tx(1000, 999)).rejects(); // fee makes this strictly worse
}

#[test]
fn swap_a_fee_parameter_relation_not_checked() {
    // F need not equal D-N
    sp_fee(SWAP_A, 997, 1000, 5).tx(swap_a_tx(1000, 1000)).accepts();
    sp_fee(SWAP_A, 997, 1000, 0).tx(swap_a_tx(1000, 1000)).rejects();
    sp_fee(SWAP_A, 997, 1000, 0).tx(swap_a_tx(1000, 1004)).accepts();
    sp_fee(SWAP_A, 997, 1000, 0).tx(swap_a_tx(1000, 1003)).rejects();
}

#[test]
fn swap_a_output_checks() {
    let mut t = swap_a_tx(1100, 910);
    t.outputs[0].asset = OTHER;
    sp(SWAP_A).tx(t).rejects();
    let mut t = swap_a_tx(1100, 910);
    t.outputs[1].asset = OTHER;
    sp(SWAP_A).tx(t).rejects();
    let mut t = swap_a_tx(1100, 910);
    t.outputs[0].script = vec![BAD];
    sp(SWAP_A).tx(t).rejects();
    // output1 script is not required
    let mut t = swap_a_tx(1100, 910);
    t.outputs[1].script = vec![BAD];
    sp(SWAP_A).tx(t).accepts();
    // missing output1
    let mut t = swap_a_tx(1100, 910);
    t.outputs.truncate(1);
    sp(SWAP_A).tx(t).rejects();
    // sibling input B missing
    let mut t = swap_a_tx(1100, 910);
    t.inputs.truncate(1);
    sp(SWAP_A).tx(t).rejects();
}

#[test]
fn swap_a_overflow_rejections() {
    // r0*D high limb nonzero
    let t = tx(0, [1 << 60, 1000, 5, 5], [1 << 60, 1000, 5]);
    sp(SWAP_A).tx(t).rejects();
    // n0*N high limb nonzero
    let t = tx(0, [1, 1, 5, 5], [1 << 60, 1_000_000, 5]);
    sp(SWAP_A).tx(t).rejects();
    // sum carry: N=F=2^63, D=1
    let h = 1u64 << 63;
    sp_fee(SWAP_A, h, 1, h).tx(tx(0, [1, 1, 5, 5], [1, 1, 5])).rejects();
    sp_fee(SWAP_A, h, 1, h).tx(tx(0, [1, 1, 5, 5], [0, 1, 5])).accepts();
    // sum exactly 2^64-1 is not a carry
    sp_fee(SWAP_A, h, 1, h - 1).tx(tx(0, [1, 1, 5, 5], [1, 1, 5])).accepts();
    // full 128-bit final product (adjusted*n1 exceeds 64 bits)
    sp_fee(SWAP_A, 1, 1, u64::MAX / 2).tx(tx(0, [1, 1, 5, 5], [1, 1 << 40, 5])).accepts();
}

#[test]
fn swap_b_boundary() {
    sp(SWAP_B).tx(swap_b_tx(910, 1100)).accepts();
    sp(SWAP_B).tx(swap_b_tx(909, 1100)).rejects();
    sp(SWAP_B).tx(swap_b_tx(1000, 1000)).accepts();
    sp(SWAP_B).tx(swap_b_tx(999, 1000)).rejects();
    sp_fee(SWAP_B, 997, 1000, 5).tx(swap_b_tx(1000, 1000)).accepts();
}

#[test]
fn swap_b_output_checks() {
    let mut t = swap_b_tx(910, 1100);
    t.outputs[0].asset = OTHER;
    sp(SWAP_B).tx(t).rejects();
    let mut t = swap_b_tx(910, 1100);
    t.outputs[1].asset = OTHER;
    sp(SWAP_B).tx(t).rejects();
    let mut t = swap_b_tx(910, 1100);
    t.outputs[1].script = vec![BAD];
    sp(SWAP_B).tx(t).rejects();
    let mut t = swap_b_tx(910, 1100);
    t.outputs[0].script = vec![BAD]; // not required
    sp(SWAP_B).tx(t).accepts();
    let mut t = swap_b_tx(910, 1100);
    t.inputs[0].asset = OTHER; // sibling asset not inspected
    sp(SWAP_B).tx(t).accepts();
}

#[test]
fn swap_b_overflow_rejections() {
    sp(SWAP_B).tx(tx(1, [1000, 1 << 60, 5, 5], [1000, 1 << 60, 5])).rejects();
    sp(SWAP_B).tx(tx(1, [1, 1, 5, 5], [1_000_000, 1 << 60, 5])).rejects();
    let h = 1u64 << 63;
    sp_fee(SWAP_B, h, 1, h).tx(tx(1, [1, 1, 5, 5], [1, 1, 5])).rejects();
    sp_fee(SWAP_B, h, 1, h).tx(tx(1, [1, 1, 5, 5], [1, 0, 5])).accepts();
}

// ---------------- removals ----------------

// s = 1000 LP outstanding, user burns b=100 back into reserve
const LRES: u64 = L - 1000;

fn rem_a(r0: u64, n0: u64, l2: u64) -> Tx { tx(0, [r0, 777, LRES, 100], [n0, 777, l2]) }
fn rem_b(r1: u64, n1: u64, l2: u64) -> Tx { tx(1, [777, r1, LRES, 100], [777, n1, l2]) }

#[test]
fn remove_a_bounds() {
    sp(REM_A).tx(rem_a(2000, 1800, LRES + 100)).accepts(); // exact floor
    sp(REM_A).tx(rem_a(2000, 1801, LRES + 100)).accepts(); // floor-1 when integral
    sp(REM_A).tx(rem_a(2000, 1799, LRES + 100)).rejects(); // p0=201 too much
    sp(REM_A).tx(rem_a(2055, 1850, LRES + 100)).accepts(); // p0=205 floor
    sp(REM_A).tx(rem_a(2055, 1851, LRES + 100)).rejects(); // p0=204: floor-1 non integral
    sp(REM_A).tx(rem_a(2055, 1849, LRES + 100)).rejects(); // p0=206 ceil
    // zero LP burned and nothing removed
    sp(REM_A).tx(rem_a(2000, 1999, LRES)).rejects(); // p0=1 > 0
    // n0 >= r0 strictly forbidden
    sp(REM_A).tx(rem_a(2000, 2000, LRES)).rejects();
    sp(REM_A).tx(rem_a(2000, 2001, LRES)).rejects();
}

#[test]
fn remove_a_other_checks() {
    let mut t = rem_a(2000, 1800, LRES + 100);
    t.inputs[3].asset = OTHER;
    sp(REM_A).tx(t).rejects();
    let mut t = rem_a(2000, 1800, LRES + 100);
    t.inputs[3].amount = 0; // user LP amount not inspected
    sp(REM_A).tx(t).accepts();
    let mut t = rem_a(2000, 1800, LRES + 100);
    t.outputs[0].asset = OTHER;
    sp(REM_A).tx(t).rejects();
    let mut t = rem_a(2000, 1800, LRES + 100);
    t.outputs[1].asset = OTHER;
    sp(REM_A).tx(t).rejects();
    let mut t = rem_a(2000, 1800, LRES + 100);
    t.outputs[0].script = vec![BAD];
    sp(REM_A).tx(t).rejects();
    let mut t = rem_a(2000, 1800, LRES + 100);
    t.outputs[2].script = vec![BAD]; // LP reserve script not checked here
    t.outputs[2].asset = OTHER; // nor its asset
    sp(REM_A).tx(t).accepts();
    let mut t = rem_a(2000, 1800, LRES + 100);
    t.inputs.truncate(3); // no input3
    sp(REM_A).tx(t).rejects();
    let mut t = rem_a(2000, 1800, LRES + 100);
    t.inputs[1].asset = OTHER; // sibling not inspected
    t.inputs[1].amount = 0;
    sp(REM_A).tx(t).accepts();
    let mut t = rem_a(2000, 1800, LRES + 100);
    t.outputs.truncate(2); // no LP output
    sp(REM_A).tx(t).rejects();
}

#[test]
fn remove_a_wraparound_arithmetic() {
    // l' < l wraps: b = l' - l mod 2^64 huge; the policy as written then needs p0*s <= b*r0
    // L - l wraps when l > L: s tiny/huge as modular value
    let t = tx(0, [10, 1, L + 5, 1], [0, 1, L + 5]);
    // s = (L-(L+5)) mod 2^64 = 2^64-5; b=0 -> mid=0; p0=10: 10*s > 0 -> reject
    sp(REM_A).tx(t).rejects();
}

#[test]
fn remove_b_bounds() {
    sp(REM_B).tx(rem_b(2000, 1800, LRES + 100)).accepts();
    sp(REM_B).tx(rem_b(2000, 1801, LRES + 100)).accepts();
    sp(REM_B).tx(rem_b(2000, 1799, LRES + 100)).rejects();
    sp(REM_B).tx(rem_b(2055, 1850, LRES + 100)).accepts();
    sp(REM_B).tx(rem_b(2055, 1851, LRES + 100)).rejects();
    sp(REM_B).tx(rem_b(2055, 1849, LRES + 100)).rejects();
    sp(REM_B).tx(rem_b(2000, 2000, LRES)).rejects();
}

#[test]
fn remove_b_other_checks() {
    let mut t = rem_b(2000, 1800, LRES + 100);
    t.inputs[3].asset = OTHER;
    sp(REM_B).tx(t).rejects();
    let mut t = rem_b(2000, 1800, LRES + 100);
    t.inputs[3].amount = 0;
    sp(REM_B).tx(t).accepts();
    let mut t = rem_b(2000, 1800, LRES + 100);
    t.outputs[1].script = vec![BAD];
    sp(REM_B).tx(t).rejects();
    let mut t = rem_b(2000, 1800, LRES + 100);
    t.outputs[0].script = vec![BAD]; // output0 script not required
    sp(REM_B).tx(t).accepts();
    let mut t = rem_b(2000, 1800, LRES + 100);
    t.outputs[0].asset = OTHER;
    sp(REM_B).tx(t).rejects();
    let mut t = rem_b(2000, 1800, LRES + 100);
    t.outputs[1].asset = OTHER;
    sp(REM_B).tx(t).rejects();
    let mut t = rem_b(2000, 1800, LRES + 100);
    t.inputs.remove(0); // shifts indices, sibling A now has wrong layout -> input3 missing
    t.index = 0;
    sp(REM_B).tx(t).rejects();
}

// ---------------- LP add ----------------

// outstanding s=1000, reserves 2000/4000; deposit 200 -> d1=400, m=100
fn add(r0: u64, r1: u64, n0: u64, n1: u64, l2: u64) -> Tx { tx(2, [r0, r1, LRES, 0], [n0, n1, l2]) }

#[test]
fn lp_add_bounds() {
    sp(LP_ADD).tx(add(2000, 4000, 2200, 4400, LRES - 100)).accepts();
    // deposit ratio: strict upper, floor only
    sp(LP_ADD).tx(add(2000, 4000, 2200, 4401, LRES - 100)).rejects();
    sp(LP_ADD).tx(add(2000, 4000, 2200, 4399, LRES - 100)).rejects(); // floor-1 rejected: strict upper bound
    sp(LP_ADD).tx(add(2000, 4000, 2201, 4402, LRES - 100)).accepts(); // d0=201,d1=402; m=100 (201000/2000=100.5)
    sp(LP_ADD).tx(add(2000, 4000, 2201, 4403, LRES - 100)).rejects();
    // LP minted bounds
    sp(LP_ADD).tx(add(2000, 4000, 2200, 4400, LRES - 101)).rejects();
    sp(LP_ADD).tx(add(2000, 4000, 2200, 4400, LRES - 99)).accepts(); // floor-1 (integral ratio)
    sp(LP_ADD).tx(add(2000, 4000, 2201, 4402, LRES - 101)).rejects(); // ceil of 100.5 not allowed
    sp(LP_ADD).tx(add(2000, 4000, 2201, 4402, LRES - 100)).accepts();
    sp(LP_ADD).tx(add(2000, 4000, 2201, 4402, LRES - 99)).rejects(); // 99: (m+1)*r0=200000 < 201000
}

#[test]
fn lp_add_other_checks() {
    // nothing minted
    sp(LP_ADD).tx(add(2000, 4000, 2200, 4400, LRES)).rejects();
    // reserve grows
    sp(LP_ADD).tx(add(2000, 4000, 2200, 4400, LRES + 1)).rejects();
    let mut t = add(2000, 4000, 2200, 4400, LRES - 100);
    t.outputs[2].asset = OTHER;
    sp(LP_ADD).tx(t).rejects();
    let mut t = add(2000, 4000, 2200, 4400, LRES - 100);
    t.outputs[2].script = vec![BAD];
    sp(LP_ADD).tx(t).rejects();
    // pool assets/scripts not checked
    let mut t = add(2000, 4000, 2200, 4400, LRES - 100);
    t.outputs[0].asset = OTHER;
    t.outputs[1].script = vec![BAD];
    t.inputs[0].asset = OTHER;
    sp(LP_ADD).tx(t).accepts();
    // missing output
    let mut t = add(2000, 4000, 2200, 4400, LRES - 100);
    t.outputs.truncate(2);
    sp(LP_ADD).tx(t).rejects();
    // empty pool rejects (strict bound 0<0)
    sp(LP_ADD).tx(add(0, 0, 0, 0, LRES - 100)).rejects();
    sp(LP_ADD).tx(add(0, 0, 100, 100, LRES - 100)).rejects();
}

#[test]
fn lp_add_wrapping_deposits() {
    // n0 < r0: d0 wraps to huge; ratio checks fail under u128 products
    sp(LP_ADD).tx(add(2000, 4000, 1000, 4400, LRES - 100)).rejects();
    // zero deposit on both sides: d=0 -> need 0<=0 < 1*r0 ok; m*r0 <= 0 -> m>0 fails
    sp(LP_ADD).tx(add(2000, 4000, 2000, 4000, LRES - 1)).rejects();
}

// ---------------- LP remove ----------------

fn lrem(l2: u64, u: u64) -> Tx { tx(2, [1, 1, LRES, u], [1, 1, l2]) }

#[test]
fn lp_remove_bounds() {
    sp(LP_REM).tx(lrem(LRES + 100, 100)).accepts();
    sp(LP_REM).tx(lrem(LRES + 100, 99)).rejects();
    sp(LP_REM).tx(lrem(LRES + 100, 500)).accepts();
    sp(LP_REM).tx(lrem(LRES + 1, 1)).accepts();
    sp(LP_REM).tx(lrem(LRES, 1000)).rejects();
    sp(LP_REM).tx(lrem(LRES - 1, 1000)).rejects();
    // may exceed premint cap: no check
    sp(LP_REM).tx(lrem(L + 500, 1 << 62)).accepts();
}

#[test]
fn lp_remove_other_checks() {
    let mut t = lrem(LRES + 100, 100);
    t.inputs[3].asset = OTHER;
    sp(LP_REM).tx(t).rejects();
    let mut t = lrem(LRES + 100, 100);
    t.outputs[2].asset = OTHER;
    sp(LP_REM).tx(t).rejects();
    let mut t = lrem(LRES + 100, 100);
    t.outputs[2].script = vec![BAD];
    sp(LP_REM).tx(t).rejects();
    let mut t = lrem(LRES + 100, 100);
    t.inputs.truncate(3);
    sp(LP_REM).tx(t).rejects();
    // pool outputs unconstrained
    let mut t = lrem(LRES + 100, 100);
    t.outputs.truncate(3);
    t.outputs[0].asset = OTHER;
    t.outputs[0].script = vec![BAD];
    sp(LP_REM).tx(t).accepts();
}

// ---------------- creation ----------------

fn create(d0: u64, d1: u64, m: u64) -> (Tx, String) {
    let mut t = Tx {
        inputs: vec![Input { issuance: Some(L), ..input(OTHER, 1000) }],
        outputs: vec![output(A0, d0), output(A1, d1), output(LP, L.wrapping_sub(m))],
        ..Default::default()
    };
    t.outputs.push(output(LP, m));
    (t, m.to_string())
}

#[test]
fn creation_sqrt_bounds() {
    for (d0, d1, m, ok) in [
        (1_000_000u64, 4_000_000u64, 2_000_000u64, true),
        (1_000_000, 4_000_000, 1_999_999, false), // floor-1 not allowed when product exact? upper (m+1)^2 > prod holds only strictly
        (1_000_000, 4_000_000, 2_000_001, false),
        (1, 10, 3, true),
        (1, 10, 2, false),
        (1, 10, 4, false),
        (0, 0, 0, true),
        (0, 5, 0, true),
        (0, 5, 1, false),
        (1 << 63, 1 << 63, 1 << 63, true), // 2^126 product beyond u64
        (1 << 63, 1 << 63, (1 << 63) - 1, false),
        (u64::MAX, u64::MAX, u64::MAX, false), // (m+1) wraps to 0
        (u64::MAX, u64::MAX, u64::MAX - 1, false), // (m+1)^2 == product, strict
        (u64::MAX, u64::MAX - 1, u64::MAX - 1, true),
    ] {
        let (t, m) = create(d0, d1, m);
        let s = sp(CREATE).witness("M", &m).tx(t);
        if ok { s.accepts() } else { s.rejects() }
    }
}

#[test]
fn creation_other_checks() {
    let (t, m) = create(1_000_000, 4_000_000, 2_000_000);
    // wrong output2 amount
    let mut bad = t.clone();
    bad.outputs[2].amount += 1;
    sp(CREATE).witness("M", &m).tx(bad).rejects();
    // output2 asset not checked, output3 absent is fine
    let mut ok = t.clone();
    ok.outputs[2].asset = OTHER;
    ok.outputs.truncate(3);
    sp(CREATE).witness("M", &m).tx(ok).accepts();
    // deposit assets
    let mut bad = t.clone();
    bad.outputs[0].asset = OTHER;
    sp(CREATE).witness("M", &m).tx(bad).rejects();
    let mut bad = t.clone();
    bad.outputs[1].asset = A0;
    sp(CREATE).witness("M", &m).tx(bad).rejects();
    // scripts unconstrained
    let mut ok = t.clone();
    ok.outputs[0].script = vec![BAD];
    ok.outputs[1].script = vec![BAD];
    sp(CREATE).witness("M", &m).tx(ok).accepts();
    // issuance amount
    for amount in [L - 1, L + 1, 0] {
        let mut bad = t.clone();
        bad.inputs[0].issuance = Some(amount);
        sp(CREATE).witness("M", &m).tx(bad).rejects();
    }
    // no issuance
    let mut bad = t.clone();
    bad.inputs[0].issuance = None;
    sp(CREATE).witness("M", &m).tx(bad).rejects();
    // missing output
    let mut bad = t.clone();
    bad.outputs.truncate(2);
    sp(CREATE).witness("M", &m).tx(bad).rejects();
    // issuance on a different index than 0 does not count
    let mut bad = t.clone();
    bad.inputs[0].issuance = None;
    bad.inputs.push(Input { issuance: Some(L), ..input(OTHER, 1) });
    sp(CREATE).witness("M", &m).tx(bad).rejects();
}
