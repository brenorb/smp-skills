mod common;
use common::{Input, Output, Spend, Tx};

const L: u64 = 2_000_000_000_000_000;
const A0: u8 = 0xa0;
const A1: u8 = 0xa1;
const LP: u8 = 0xcc;
const SELF: [u8; 1] = [0x51];
const OTHER: [u8; 1] = [0x52];

fn h(b: u8) -> String {
    format!("0x{}", hex::encode([b; 32]))
}
fn pos(s: Spend) -> Spend {
    s.param("IN_A", "0").param("IN_B", "1").param("IN_LP", "2").param("IN_USER_LP", "3")
        .param("OUT_A", "0").param("OUT_B", "1").param("OUT_LP", "2")
        .param("ASSET0", &h(A0)).param("ASSET1", &h(A1)).param("LP_ASSET", &h(LP))
}
fn inp(asset: u8, amount: u64, script: &[u8]) -> Input {
    Input { asset: [asset; 32], amount, script: script.to_vec(), ..Default::default() }
}
fn out(asset: u8, amount: u64, script: &[u8]) -> Output {
    Output { asset: [asset; 32], amount, script: script.to_vec() }
}
fn tx(index: usize, inputs: Vec<Input>, outputs: Vec<Output>) -> Tx {
    Tx { index, inputs, outputs, ..Default::default() }
}

// ---------- 1. creation ----------
const CREATE: &str = include_str!("../simf/contract.simf");
fn create(d0: u64, d1: u64, m: u64, out2: u64) -> (Spend<'static>, Tx) {
    let t = tx(
        0,
        vec![Input { issuance: Some(L), ..inp(5, 1000, &SELF) }],
        vec![out(A0, d0, &OTHER), out(A1, d1, &OTHER), out(0x77, out2, &OTHER), out(LP, m, &OTHER)],
    );
    (pos(Spend::new(CREATE)).witness("M", &m.to_string()), t)
}
#[test]
fn creation_sqrt_bounds() {
    for (d0, d1, m, ok) in [
        (1_000_000u64, 4_000_000u64, 2_000_000u64, true),
        (1_000_000, 4_000_000, 1_999_999, false), // strict upper bound at perfect square
        (1_000_000, 4_000_000, 2_000_001, false),
        (2, 3, 2, true),
        (2, 3, 1, false),
        (2, 3, 3, false),
        (0, 0, 0, true), // no positive-m or deposit check
        (0, 0, 1, false),
        (u64::MAX, u64::MAX - 2, u64::MAX - 2, true), // full 128-bit product
        (u64::MAX, u64::MAX, u64::MAX - 1, false),    // (m+1)^2 == p, strict
        (u64::MAX, u64::MAX, u64::MAX, false),        // (m+1) wraps to 0
    ] {
        let (s, t) = create(d0, d1, m, L.wrapping_sub(m));
        if ok { s.tx(t).accepts() } else { s.tx(t).rejects() }
    }
}
#[test]
fn creation_other_requirements() {
    let (s, t) = create(2, 3, 2, L - 1); // wrong output2 amount
    s.tx(t).rejects();
    // output2 asset and scripts are unchecked
    let (s, t) = create(2, 3, 2, L - 2);
    s.tx(t).accepts();
    // wrong deposit assets
    let (s, mut t) = create(2, 3, 2, L - 2);
    t.outputs[0].asset = [A1; 32];
    s.tx(t).rejects();
    let (s, mut t) = create(2, 3, 2, L - 2);
    t.outputs[1].asset = [A0; 32];
    s.tx(t).rejects();
    // wrong / missing / absent issuance
    for iss in [Some(L - 1), Some(L + 1), None] {
        let (s, mut t) = create(2, 3, 2, L - 2);
        t.inputs[0].issuance = iss;
        s.tx(t).rejects();
    }
    // missing output 2
    let (s, mut t) = create(2, 3, 2, L - 2);
    t.outputs.truncate(2);
    s.tx(t).rejects();
    // extra input / creation at another index is not checked
    let (s, mut t) = create(2, 3, 2, L - 2);
    t.inputs.push(inp(9, 1, &OTHER));
    s.tx(t).accepts();
}

// ---------- 2/3. swaps ----------
const SWAP_A: &str = include_str!("../simf/pool_a_swap.simf");
const SWAP_B: &str = include_str!("../simf/pool_b_swap.simf");
fn swap_spend(src: &str, n: u64, d: u64, f: u64) -> Spend<'_> {
    pos(Spend::new(src)).param("N", &n.to_string()).param("D", &d.to_string()).param("F", &f.to_string())
}
fn swap_a(n0: u64, n1: u64) -> Tx {
    tx(0, vec![inp(A0, 1000, &SELF), inp(A1, 1000, &OTHER)], vec![out(A0, n0, &SELF), out(A1, n1, &OTHER)])
}
fn swap_b(n0: u64, n1: u64) -> Tx {
    tx(1, vec![inp(A0, 1000, &OTHER), inp(A1, 1000, &SELF)], vec![out(A0, n0, &OTHER), out(A1, n1, &SELF)])
}
#[test]
fn swap_a_boundary() {
    // deposit A: (3000 + 1100*997) * n1 >= 1e9  => n1 >= 910 (909.3)
    swap_spend(SWAP_A, 997, 1000, 3).tx(swap_a(1100, 910)).accepts();
    swap_spend(SWAP_A, 997, 1000, 3).tx(swap_a(1100, 909)).rejects();
    // no direction guard: reserves unchanged is fine, any n0 with enough compensation too
    swap_spend(SWAP_A, 997, 1000, 3).tx(swap_a(1000, 1000)).accepts();
    // withdrawing A while adding B satisfies the formula in the other direction
    swap_spend(SWAP_A, 997, 1000, 3).tx(swap_a(910, 1100)).accepts();
    // F is independent from D-N: F=0, N=D keeps the invariant strict
    swap_spend(SWAP_A, 1000, 1000, 0).tx(swap_a(1000, 1000)).accepts();
    swap_spend(SWAP_A, 1000, 1000, 0).tx(swap_a(900, 1000)).rejects();
}
#[test]
fn swap_a_structure() {
    let s = || swap_spend(SWAP_A, 997, 1000, 3);
    let mut t = swap_a(1100, 910);
    t.outputs[0].script = OTHER.to_vec(); // output0 must be self
    s().tx(t).rejects();
    let mut t = swap_a(1100, 910);
    t.outputs[1].script = SELF.to_vec(); // output1 script is free
    s().tx(t).accepts();
    let mut t = swap_a(1100, 910);
    t.outputs[0].asset = [A1; 32];
    s().tx(t).rejects();
    let mut t = swap_a(1100, 910);
    t.outputs[1].asset = [A0; 32];
    s().tx(t).rejects();
    let mut t = swap_a(1100, 910);
    t.inputs[1].asset = [0x99; 32]; // sibling asset not checked
    t.outputs.push(out(0x42, 5, &OTHER)); // extra outputs / inputs OK
    t.inputs.push(inp(0x42, 5, &OTHER));
    s().tx(t).accepts();
    let mut t = swap_a(1100, 910);
    t.inputs.truncate(1); // missing input 1
    s().tx(t).rejects();
}
#[test]
fn swap_overflow_rejections() {
    let big = 1u64 << 63;
    // r0*F high limb nonzero
    let t = tx(0, vec![inp(A0, big, &SELF), inp(A1, 1, &OTHER)], vec![out(A0, 1, &SELF), out(A1, 1, &OTHER)]);
    swap_spend(SWAP_A, 1, 1, 4).tx(t).rejects();
    // n0*N high limb nonzero
    let t = tx(0, vec![inp(A0, 1, &SELF), inp(A1, 1, &OTHER)], vec![out(A0, big, &SELF), out(A1, 1, &OTHER)]);
    swap_spend(SWAP_A, 4, 1, 0).tx(t).rejects();
    // r0*D high limb nonzero
    let t = tx(0, vec![inp(A0, big, &SELF), inp(A1, 1, &OTHER)], vec![out(A0, 1, &SELF), out(A1, 1, &OTHER)]);
    swap_spend(SWAP_A, 0, 4, 0).tx(t).rejects();
    // t1 + t2 carry: 2^62*2 + 2^62*2 = 2^64
    let q = 1u64 << 62;
    let t = tx(0, vec![inp(A0, q, &SELF), inp(A1, 1, &OTHER)], vec![out(A0, q, &SELF), out(A1, 1, &OTHER)]);
    swap_spend(SWAP_A, 2, 1, 2).tx(t).rejects();
    // just below the carry boundary accepts: 2^62*2 + (2^62-1)*2
    let t = tx(0, vec![inp(A0, q, &SELF), inp(A1, 1, &OTHER)], vec![out(A0, q - 1, &SELF), out(A1, 1000, &OTHER)]);
    swap_spend(SWAP_A, 2, 1, 2).tx(t).accepts();
}
#[test]
fn swap_b_boundary_and_structure() {
    // deposit B: (3000 + 1100*997)*n0 >= 1e9
    swap_spend(SWAP_B, 997, 1000, 3).tx(swap_b(910, 1100)).accepts();
    swap_spend(SWAP_B, 997, 1000, 3).tx(swap_b(909, 1100)).rejects();
    let s = || swap_spend(SWAP_B, 997, 1000, 3);
    let mut t = swap_b(910, 1100);
    t.outputs[1].script = OTHER.to_vec(); // output1 must be self
    s().tx(t).rejects();
    let mut t = swap_b(910, 1100);
    t.outputs[0].script = SELF.to_vec(); // output0 script free
    s().tx(t).accepts();
    let mut t = swap_b(910, 1100);
    t.outputs[0].asset = [A1; 32];
    s().tx(t).rejects();
    let mut t = swap_b(910, 1100);
    t.outputs[1].asset = [A0; 32];
    s().tx(t).rejects();
    let mut t = swap_b(910, 1100);
    t.inputs[0].asset = [0x66; 32]; // sibling input asset is not checked
    s().tx(t).accepts();
    // overflow rejection in B
    let big = 1u64 << 63;
    let t = tx(1, vec![inp(A0, 1, &OTHER), inp(A1, big, &SELF)], vec![out(A0, 1, &OTHER), out(A1, 1, &SELF)]);
    swap_spend(SWAP_B, 1, 1, 4).tx(t).rejects();
}

// ---------- 4/5. removals ----------
const RM_A: &str = include_str!("../simf/pool_a_remove.simf");
const RM_B: &str = include_str!("../simf/pool_b_remove.simf");
// reserve 1000, new 900 -> p=100; outstanding s = 1000 => l = L-1000
fn rm_a(n0: u64, b: u64) -> Tx {
    let l = L - 1000;
    tx(
        0,
        vec![inp(A0, 1000, &SELF), inp(A1, 500, &OTHER), inp(LP, l, &OTHER), inp(LP, 7, &OTHER)],
        vec![out(A0, n0, &SELF), out(A1, 500, &OTHER), out(LP, l + b, &OTHER)],
    )
}
fn rm_b(n1: u64, b: u64) -> Tx {
    let l = L - 1000;
    tx(
        1,
        vec![inp(A0, 500, &OTHER), inp(A1, 1000, &SELF), inp(LP, l, &OTHER), inp(LP, 7, &OTHER)],
        vec![out(A0, 500, &OTHER), out(A1, n1, &SELF), out(LP, l + b, &OTHER)],
    )
}
#[test]
fn remove_a_bounds() {
    // p*s=100_000 <= b*1000 <= 101*1000
    for (b, ok) in [(99, false), (100, true), (101, true), (102, false)] {
        let s = pos(Spend::new(RM_A));
        if ok { s.tx(rm_a(900, b)).accepts() } else { pos(Spend::new(RM_A)).tx(rm_a(900, b)).rejects() }
    }
}
#[test]
fn remove_a_structure() {
    let s = || pos(Spend::new(RM_A));
    s().tx(rm_a(1000, 0)).rejects(); // n0 < r0 strict
    s().tx(rm_a(1100, 0)).rejects();
    let mut t = rm_a(900, 100);
    t.outputs[0].script = OTHER.to_vec();
    s().tx(t).rejects();
    let mut t = rm_a(900, 100);
    t.outputs[0].asset = [A1; 32];
    s().tx(t).rejects();
    let mut t = rm_a(900, 100);
    t.outputs[1].asset = [A0; 32];
    s().tx(t).rejects();
    let mut t = rm_a(900, 100);
    t.inputs[3].asset = [A0; 32]; // input3 must be LP
    s().tx(t).rejects();
    let mut t = rm_a(900, 100);
    t.inputs[3].amount = 0; // input3 amount not inspected
    t.outputs[2].asset = [0x11; 32]; // LP reserve asset/script not checked here
    t.outputs[2].script = vec![0x99];
    t.outputs[1].amount = 12345; // sibling reserve imposes no constraint
    s().tx(t).accepts();
    let mut t = rm_a(900, 100);
    t.outputs.truncate(2); // missing LP output
    s().tx(t).rejects();
    let mut t = rm_a(900, 100);
    t.inputs.truncate(3); // missing input 3
    s().tx(t).rejects();
    // wrapping: l' < l gives b = wrapped; with s tiny this must not be accepted by accident
    let mut t = rm_a(900, 100);
    t.outputs[2].amount = 5;
    s().tx(t).rejects();
}
#[test]
fn remove_b_bounds_and_structure() {
    for (b, ok) in [(99, false), (100, true), (101, true), (102, false)] {
        let s = pos(Spend::new(RM_B));
        if ok { s.tx(rm_b(900, b)).accepts() } else { s.tx(rm_b(900, b)).rejects() }
    }
    let s = || pos(Spend::new(RM_B));
    s().tx(rm_b(1000, 0)).rejects();
    let mut t = rm_b(900, 100);
    t.outputs[1].script = OTHER.to_vec();
    s().tx(t).rejects();
    let mut t = rm_b(900, 100);
    t.outputs[0].script = vec![0x77]; // output0 script free
    s().tx(t).accepts();
    let mut t = rm_b(900, 100);
    t.outputs[0].asset = [A1; 32];
    s().tx(t).rejects();
    let mut t = rm_b(900, 100);
    t.inputs[3].asset = [A1; 32];
    s().tx(t).rejects();
    let mut t = rm_b(900, 100);
    t.inputs.truncate(1);
    s().tx(t).rejects();
}

// ---------- 6. LP add ----------
const LP_ADD: &str = include_str!("../simf/lp_add.simf");
// pool 1000/2000, outstanding s=1e14 => l = L - 1e14; deposit d0 = 100
fn add(n0: u64, n1: u64, m: u64) -> Tx {
    let l = L - 100_000_000_000_000;
    tx(
        2,
        vec![inp(A0, 1000, &OTHER), inp(A1, 2000, &OTHER), inp(LP, l, &SELF)],
        vec![out(A0, n0, &OTHER), out(A1, n1, &OTHER), out(LP, l - m, &SELF)],
    )
}
#[test]
fn lp_add_bounds() {
    let s = || pos(Spend::new(LP_ADD));
    let m = 10_000_000_000_000u64; // d0*s/r0 = 1e13 exactly
    s().tx(add(1100, 2200, m)).accepts();
    s().tx(add(1100, 2200, m - 1)).accepts(); // inclusive upper bound on integral ratio
    s().tx(add(1100, 2200, m - 2)).rejects();
    s().tx(add(1100, 2200, m + 1)).rejects();
    // deposit ratio: d1 = floor(d0*r1/r0) = 200; strict upper bound
    s().tx(add(1100, 2199, m)).rejects();
    s().tx(add(1100, 2201, m)).rejects();
    // non-integral ratio: d0=3 => d1=floor(6)=... use d0=1: d1=2 ; d0*s/r0 = 1e11
    s().tx(add(1001, 2002, 100_000_000_000)).accepts();
    // r0=1000, d0=7, r1=2000 -> d1=14, m = 7e14/1000 = 7e11 integral; use d0 with fraction below
}
#[test]
fn lp_add_structure() {
    let s = || pos(Spend::new(LP_ADD));
    let m = 10_000_000_000_000u64;
    s().tx(add(1100, 2200, 0)).rejects(); // l' < l strict
    let mut t = add(1100, 2200, m);
    t.outputs[2].script = OTHER.to_vec();
    s().tx(t).rejects();
    let mut t = add(1100, 2200, m);
    t.outputs[2].asset = [A0; 32];
    s().tx(t).rejects();
    let mut t = add(1100, 2200, m);
    t.outputs[0].asset = [0x31; 32]; // pool assets and scripts not checked
    t.outputs[1].script = vec![0x44];
    s().tx(t).accepts();
    let mut t = add(1100, 2200, m);
    t.outputs.truncate(2);
    s().tx(t).rejects();
    // l' > l is rejected (not an add)
    let mut t = add(1100, 2200, m);
    t.outputs[2].amount = L; // > l
    s().tx(t).rejects();
    // empty pool: both reserves zero => strict bound 0 < 0 rejects
    let l = L - 100;
    let t = tx(
        2,
        vec![inp(A0, 0, &OTHER), inp(A1, 0, &OTHER), inp(LP, l, &SELF)],
        vec![out(A0, 10, &OTHER), out(A1, 10, &OTHER), out(LP, l - 1, &SELF)],
    );
    s().tx(t).rejects();
}

// ---------- 7. LP remove ----------
const LP_RM: &str = include_str!("../simf/lp_remove.simf");
fn lprm(l2: u64, user_asset: u8, user_amt: u64) -> Tx {
    tx(
        2,
        vec![inp(A0, 1, &OTHER), inp(A1, 1, &OTHER), inp(LP, 1000, &SELF), inp(user_asset, user_amt, &OTHER)],
        vec![out(A0, 1, &OTHER), out(A1, 1, &OTHER), out(LP, l2, &SELF)],
    )
}
#[test]
fn lp_remove_cases() {
    let s = || pos(Spend::new(LP_RM));
    s().tx(lprm(1100, LP, 100)).accepts(); // b == u
    s().tx(lprm(1100, LP, 1_000_000)).accepts();
    s().tx(lprm(1100, LP, 99)).rejects(); // b > u
    s().tx(lprm(1000, LP, 100)).rejects(); // strict l < l'
    s().tx(lprm(900, LP, 100)).rejects();
    s().tx(lprm(1100, A0, 100)).rejects(); // input3 asset
    let mut t = lprm(1100, LP, 100);
    t.outputs[2].script = OTHER.to_vec();
    s().tx(t).rejects();
    let mut t = lprm(1100, LP, 100);
    t.outputs[2].asset = [A0; 32];
    s().tx(t).rejects();
    let mut t = lprm(1100, LP, 100);
    t.inputs.truncate(3);
    s().tx(t).rejects();
    // no premint cap, no pool or payout checks
    let mut t = lprm(1100, LP, 100);
    t.outputs.truncate(3);
    t.outputs[0].amount = 0;
    t.inputs[0].amount = 0;
    s().tx(t).accepts();
    let t = tx(2, vec![inp(A0, 1, &OTHER), inp(A1, 1, &OTHER), inp(LP, 0, &SELF), inp(LP, u64::MAX, &OTHER)],
        vec![out(A0, 1, &OTHER), out(A1, 1, &OTHER), out(LP, u64::MAX, &SELF)]);
    s().tx(t).accepts();
}
