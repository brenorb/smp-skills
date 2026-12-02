mod common;
use common::{Input, Output, Spend, Tx};

const CREATION: &str = include_str!("../simf/contract.simf");
const POOL_A_SWAP: &str = include_str!("../simf/pool_a_swap.simf");
const POOL_B_SWAP: &str = include_str!("../simf/pool_b_swap.simf");
const POOL_A_REMOVE: &str = include_str!("../simf/pool_a_remove.simf");
const POOL_B_REMOVE: &str = include_str!("../simf/pool_b_remove.simf");
const LP_ADD: &str = include_str!("../simf/lp_add.simf");
const LP_REMOVE: &str = include_str!("../simf/lp_remove.simf");

const L: u64 = 2_000_000_000_000_000;
const A0: [u8; 32] = [0xa0; 32];
const A1: [u8; 32] = [0xb1; 32];
const LP: [u8; 32] = [0x1c; 32];
const OTHER: [u8; 32] = [0x77; 32];

fn s_a() -> Vec<u8> { [vec![0x51, 0x20], vec![0xaa; 32]].concat() }
fn s_b() -> Vec<u8> { [vec![0x51, 0x20], vec![0xbb; 32]].concat() }
fn s_lp() -> Vec<u8> { [vec![0x51, 0x20], vec![0xcc; 32]].concat() }
fn s_user() -> Vec<u8> { vec![0x00, 0x14, 0x11, 0x22] }

fn hex32(b: [u8; 32]) -> String { format!("0x{}", hex::encode(b)) }

/// All deployment parameters; programs ignore those they do not declare.
fn with_params<'a>(src: &str, n: u64, d: u64, f: u64) -> Spend<'a> {
    Spend::new(src)
        .param("ASSET0", &hex32(A0))
        .param("ASSET1", &hex32(A1))
        .param("LP_ASSET", &hex32(LP))
        .param("FEE_NUM", &n.to_string())
        .param("FEE_DEN", &d.to_string())
        .param("FEE_DIFF", &f.to_string())
        .param("IN_A", "0")
        .param("IN_B", "1")
        .param("IN_LP", "2")
        .param("IN_USER_LP", "3")
        .param("OUT_A", "0")
        .param("OUT_B", "1")
        .param("OUT_LP", "2")
}
fn spend<'a>(src: &str) -> Spend<'a> { with_params(src, 997, 1000, 3) }

fn inp(asset: [u8; 32], amount: u64, script: Vec<u8>, vout: u32) -> Input {
    Input { asset, amount, script, vout, ..Default::default() }
}
fn out(asset: [u8; 32], amount: u64, script: Vec<u8>) -> Output { Output { asset, amount, script } }

// ---------------------------------------------------------------- creation

fn creation_tx(d0: u64, d1: u64, issued: Option<u64>, lp_left: u64, lp_asset: [u8; 32]) -> Tx {
    Tx {
        inputs: vec![Input { issuance: issued, ..Default::default() }],
        outputs: vec![
            out(A0, d0, s_a()),
            out(A1, d1, s_b()),
            out(lp_asset, lp_left, s_lp()),
            out(LP, 2_000_000, s_user()),
            Output::fee(1_000),
        ],
        ..Default::default()
    }
}

#[test]
fn creation_accepts_exact_sqrt() {
    // d0*d1 = 4e12, sqrt = 2e6
    spend(CREATION).witness("M", "2000000").tx(creation_tx(1_000_000, 4_000_000, Some(L), L - 2_000_000, LP)).accepts();
    // non-square product 1e6*4_000_001: floor sqrt is still 2_000_000
    spend(CREATION).witness("M", "2000000").tx(creation_tx(1_000_000, 4_000_001, Some(L), L - 2_000_000, LP)).accepts();
    // output2 asset is not checked
    spend(CREATION).witness("M", "2000000").tx(creation_tx(1_000_000, 4_000_000, Some(L), L - 2_000_000, OTHER)).accepts();
}

#[test]
fn creation_rejects_wrong_m() {
    // floor-1 is rejected because the upper bound is strict: (m+1)^2 = 4e12 is not > 4e12
    spend(CREATION).witness("M", "1999999").tx(creation_tx(1_000_000, 4_000_000, Some(L), L - 1_999_999, LP)).rejects();
    spend(CREATION).witness("M", "2000001").tx(creation_tx(1_000_000, 4_000_000, Some(L), L - 2_000_001, LP)).rejects();
}

#[test]
fn creation_rejects_wrong_lp_remainder_or_issuance() {
    spend(CREATION).witness("M", "2000000").tx(creation_tx(1_000_000, 4_000_000, Some(L), L - 1_999_999, LP)).rejects();
    spend(CREATION).witness("M", "2000000").tx(creation_tx(1_000_000, 4_000_000, Some(L - 1), L - 2_000_000, LP)).rejects();
    spend(CREATION).witness("M", "2000000").tx(creation_tx(1_000_000, 4_000_000, None, L - 2_000_000, LP)).rejects();
}

#[test]
fn creation_rejects_wrong_deposit_assets() {
    let mut tx = creation_tx(1_000_000, 4_000_000, Some(L), L - 2_000_000, LP);
    tx.outputs[0].asset = OTHER;
    spend(CREATION).witness("M", "2000000").tx(tx).rejects();
    let mut tx = creation_tx(1_000_000, 4_000_000, Some(L), L - 2_000_000, LP);
    tx.outputs[1].asset = A0;
    spend(CREATION).witness("M", "2000000").tx(tx).rejects();
}

#[test]
fn creation_wrapping_semantics() {
    // m = 0 with zero deposits: 0 <= 0 < 1, no positivity check.
    spend(CREATION).witness("M", "0").tx(creation_tx(0, 0, Some(L), L, LP)).accepts();
    // m > L: (L - m) wraps modulo 2^64 and is accepted as the output2 amount.
    let m: u64 = 3_000_000_000_000_000;
    spend(CREATION).witness("M", &m.to_string()).tx(creation_tx(m, m, Some(L), L.wrapping_sub(m), LP)).accepts();
    // m = 2^64-1: (m+1) wraps to 0, upper bound d0*d1 < 0 is impossible.
    spend(CREATION).witness("M", &u64::MAX.to_string())
        .tx(creation_tx(u64::MAX, u64::MAX, Some(L), L.wrapping_sub(u64::MAX), LP)).rejects();
}

// ---------------------------------------------------------------- swaps

/// Pool A at input0 (script s_a), pool B at input1 (s_b); outputs n0 at 0, n1 at 1, payout at 2.
fn swap_tx(index: usize, r0: u64, r1: u64, n0: u64, n1: u64) -> Tx {
    Tx {
        inputs: vec![inp(A0, r0, s_a(), 0), inp(A1, r1, s_b(), 1), inp(A0, 10_000, s_user(), 2)],
        outputs: vec![out(A0, n0, s_a()), out(A1, n1, s_b()), out(A1, 39_486, s_user()), Output::fee(1_000)],
        index,
        ..Default::default()
    }
}

#[test]
fn pool_a_swap_boundary() {
    // 10_000 A in, host floor output 39_486 B
    spend(POOL_A_SWAP).tx(swap_tx(0, 1_000_000, 4_000_000, 1_010_000, 3_960_514)).accepts();
    spend(POOL_A_SWAP).tx(swap_tx(0, 1_000_000, 4_000_000, 1_010_000, 3_960_513)).rejects();
    // no direction guard: pool simply growing in both is accepted (add case)
    spend(POOL_A_SWAP).tx(swap_tx(0, 1_000_000, 4_000_000, 1_100_000, 4_400_000)).accepts();
}

#[test]
fn pool_b_swap_boundary() {
    // 40_000 B in, host floor output 9_871 A
    spend(POOL_B_SWAP).tx(swap_tx(1, 1_000_000, 4_000_000, 990_129, 4_040_000)).accepts();
    spend(POOL_B_SWAP).tx(swap_tx(1, 1_000_000, 4_000_000, 990_128, 4_040_000)).rejects();
}

#[test]
fn swaps_require_output_assets_and_self_script() {
    let ok = || swap_tx(0, 1_000_000, 4_000_000, 1_010_000, 3_960_514);
    let mut t = ok(); t.outputs[0].asset = OTHER; spend(POOL_A_SWAP).tx(t).rejects();
    let mut t = ok(); t.outputs[1].asset = OTHER; spend(POOL_A_SWAP).tx(t).rejects();
    let mut t = ok(); t.outputs[0].script = s_user(); spend(POOL_A_SWAP).tx(t).rejects();
    // output1 script is not checked by pool A
    let mut t = ok(); t.outputs[1].script = s_user(); spend(POOL_A_SWAP).tx(t).accepts();
    // sibling input asset is not checked (amount-only read)
    let mut t = ok(); t.inputs[1].asset = OTHER; spend(POOL_A_SWAP).tx(t).accepts();
    // sibling input missing rejects
    let mut t = ok(); t.inputs.truncate(1); spend(POOL_A_SWAP).tx(t).rejects();

    let okb = || swap_tx(1, 1_000_000, 4_000_000, 990_129, 4_040_000);
    let mut t = okb(); t.outputs[1].script = s_user(); spend(POOL_B_SWAP).tx(t).rejects();
    let mut t = okb(); t.outputs[0].script = s_user(); spend(POOL_B_SWAP).tx(t).accepts();
    let mut t = okb(); t.outputs[0].asset = OTHER; spend(POOL_B_SWAP).tx(t).rejects();
    let mut t = okb(); t.outputs[1].asset = OTHER; spend(POOL_B_SWAP).tx(t).rejects();
}

#[test]
fn fee_helper_rejects_high_limbs_and_carry() {
    // Mathematically equal sides; r0*D = 1e18 fits -> accepts.
    spend(POOL_A_SWAP).tx(swap_tx(0, 1_000_000_000_000_000, 1, 1_000_000_000_000_000, 1)).accepts();
    // r0*D = 1e20 has a nonzero high limb -> rejects.
    spend(POOL_A_SWAP).tx(swap_tx(0, 100_000_000_000_000_000, 1, 100_000_000_000_000_000, 1)).rejects();
    // N=D=F=1: r0*F + n0*N = 2^63 + 2^63 carries -> rejects; one less does not carry.
    let h = 1u64 << 63;
    with_params(POOL_A_SWAP, 1, 1, 1).tx(swap_tx(0, h, 1, h, 1)).rejects();
    with_params(POOL_A_SWAP, 1, 1, 1).tx(swap_tx(0, h - 1, 1, h - 1, 1)).accepts();
    // Pool B uses the same helper on r1/n1.
    spend(POOL_B_SWAP).tx(swap_tx(1, 1, 100_000_000_000_000_000, 1, 100_000_000_000_000_000)).rejects();
}

#[test]
fn fee_parameters_are_not_cross_checked() {
    // F != D - N is accepted as compiled: with F = 500 the fee-less side grows,
    // so an output the F=3 instance rejects is accepted here.
    with_params(POOL_A_SWAP, 997, 1000, 500).tx(swap_tx(0, 1_000_000, 4_000_000, 1_010_000, 3_960_513)).accepts();
}

// ---------------------------------------------------------------- pool removals

/// Pools at inputs 0/1, LP reserve at input2, user LP at input3.
fn remove_tx(index: usize, r0: u64, r1: u64, n0: u64, n1: u64, l: u64, l_new: u64, user_asset: [u8; 32], u: u64) -> Tx {
    Tx {
        inputs: vec![
            inp(A0, r0, s_a(), 0),
            inp(A1, r1, s_b(), 1),
            inp(LP, l, s_lp(), 2),
            inp(user_asset, u, s_user(), 3),
        ],
        outputs: vec![
            out(A0, n0, s_a()),
            out(A1, n1, s_b()),
            out(LP, l_new, s_lp()),
            out(A0, r0.wrapping_sub(n0), s_user()),
            out(A1, r1.wrapping_sub(n1), s_user()),
            Output::fee(1_000),
        ],
        index,
        ..Default::default()
    }
}

const LRES: u64 = L - 2_000_000; // s = 2_000_000

#[test]
fn pool_a_remove_bounds() {
    let t = |n0: u64, b: u64| remove_tx(0, 1_000_000, 4_000_000, n0, 3_600_000, LRES, LRES + b, LP, b);
    // integral ratio b*r0/s = 100_000: floor and floor-1 accepted
    spend(POOL_A_REMOVE).tx(t(900_000, 200_000)).accepts();
    spend(POOL_A_REMOVE).tx(t(900_001, 200_000)).accepts();
    spend(POOL_A_REMOVE).tx(t(899_999, 200_000)).rejects();
    spend(POOL_A_REMOVE).tx(t(900_002, 200_000)).rejects();
    // nonintegral 100_000.5: only floor
    spend(POOL_A_REMOVE).tx(t(900_000, 200_001)).accepts();
    spend(POOL_A_REMOVE).tx(t(899_999, 200_001)).rejects();
    spend(POOL_A_REMOVE).tx(t(900_001, 200_001)).rejects();
    // strict n0 < r0 even when the share inequality holds with p0 = b = 0
    spend(POOL_A_REMOVE).tx(t(1_000_000, 0)).rejects();
}

#[test]
fn pool_b_remove_bounds() {
    let t = |n1: u64, b: u64| remove_tx(1, 1_000_000, 4_000_000, 900_000, n1, LRES, LRES + b, LP, b);
    spend(POOL_B_REMOVE).tx(t(3_600_000, 200_000)).accepts();
    spend(POOL_B_REMOVE).tx(t(3_600_001, 200_000)).accepts();
    spend(POOL_B_REMOVE).tx(t(3_599_999, 200_000)).rejects();
    spend(POOL_B_REMOVE).tx(t(3_600_002, 200_000)).rejects();
    spend(POOL_B_REMOVE).tx(t(4_000_000, 0)).rejects();
}

#[test]
fn pool_removals_check_assets_scripts_and_user_lp_asset() {
    let a = || remove_tx(0, 1_000_000, 4_000_000, 900_000, 3_600_000, LRES, LRES + 200_000, LP, 200_000);
    let b = || remove_tx(1, 1_000_000, 4_000_000, 900_000, 3_600_000, LRES, LRES + 200_000, LP, 200_000);
    for (src, mk, self_out, other_out) in [(POOL_A_REMOVE, a as fn() -> Tx, 0usize, 1usize), (POOL_B_REMOVE, b, 1, 0)] {
        let mut t = mk(); t.inputs[3].asset = OTHER; spend(src).tx(t).rejects();
        let mut t = mk(); t.outputs[0].asset = OTHER; spend(src).tx(t).rejects();
        let mut t = mk(); t.outputs[1].asset = OTHER; spend(src).tx(t).rejects();
        let mut t = mk(); t.outputs[self_out].script = s_user(); spend(src).tx(t).rejects();
        // not checked: sibling output script, user LP amount, LP reserve output asset/script, payouts
        let mut t = mk(); t.outputs[other_out].script = s_user(); spend(src).tx(t).accepts();
        let mut t = mk(); t.inputs[3].amount = 1; spend(src).tx(t).accepts();
        let mut t = mk(); t.outputs[2].asset = OTHER; t.outputs[2].script = s_user(); spend(src).tx(t).accepts();
        let mut t = mk(); t.outputs.truncate(3); spend(src).tx(t).accepts();
        // missing user LP input rejects
        let mut t = mk(); t.inputs.truncate(3); spend(src).tx(t).rejects();
    }
}

// ---------------------------------------------------------------- LP reserve add

/// Pools at inputs 0/1, LP reserve (current) at input2; outputs n0, n1, l', minted to depositor.
fn add_tx(r0: u64, r1: u64, n0: u64, n1: u64, l: u64, l_new: u64) -> Tx {
    Tx {
        inputs: vec![inp(A0, r0, s_a(), 0), inp(A1, r1, s_b(), 1), inp(LP, l, s_lp(), 2)],
        outputs: vec![
            out(A0, n0, s_a()),
            out(A1, n1, s_b()),
            out(LP, l_new, s_lp()),
            out(LP, l.wrapping_sub(l_new), s_user()),
            Output::fee(1_000),
        ],
        index: 2,
        ..Default::default()
    }
}

#[test]
fn lp_add_bounds() {
    let t = |d0: u64, d1: u64, m: u64| add_tx(1_000_000, 4_000_000, 1_000_000 + d0, 4_000_000 + d1, LRES, LRES - m);
    spend(LP_ADD).tx(t(100_000, 400_000, 200_000)).accepts();
    spend(LP_ADD).tx(t(100_000, 400_000, 199_999)).accepts(); // integral: floor-1 allowed
    spend(LP_ADD).tx(t(100_000, 400_000, 200_001)).rejects();
    spend(LP_ADD).tx(t(100_000, 400_000, 199_998)).rejects();
    // deposit ratio: d1 = floor(d0*r1/r0) only (strict upper bound)
    spend(LP_ADD).tx(t(100_000, 399_999, 200_000)).rejects();
    spend(LP_ADD).tx(t(100_000, 400_001, 200_000)).rejects();
    // m must be positive
    spend(LP_ADD).tx(t(0, 0, 0)).rejects();
}

#[test]
fn lp_add_nonintegral_mint() {
    // s = 2_000_001: d0*s/r0 = 200_000.1 -> only 200_000
    let l = L - 2_000_001;
    let t = |m: u64| add_tx(1_000_000, 4_000_000, 1_100_000, 4_400_000, l, l - m);
    spend(LP_ADD).tx(t(200_000)).accepts();
    spend(LP_ADD).tx(t(199_999)).rejects();
    spend(LP_ADD).tx(t(200_001)).rejects();
    // deposit ratio nonintegral: r1 = 4_000_003, d0 = 100_000 -> d1 = floor(400_000.3) = 400_000
    let t = |d1: u64| add_tx(1_000_000, 4_000_003, 1_100_000, 4_000_003 + d1, l, l - 200_000);
    spend(LP_ADD).tx(t(400_000)).accepts();
    spend(LP_ADD).tx(t(400_001)).rejects();
}

#[test]
fn lp_add_rejects_empty_pool() {
    spend(LP_ADD).tx(add_tx(0, 0, 100_000, 400_000, LRES, LRES - 1)).rejects();
}

#[test]
fn lp_add_checks_reserve_output_only() {
    let ok = || add_tx(1_000_000, 4_000_000, 1_100_000, 4_400_000, LRES, LRES - 200_000);
    let mut t = ok(); t.outputs[2].asset = OTHER; spend(LP_ADD).tx(t).rejects();
    let mut t = ok(); t.outputs[2].script = s_user(); spend(LP_ADD).tx(t).rejects();
    // not checked: pool output assets/scripts, pool input assets, depositor output
    let mut t = ok(); t.outputs[0].asset = OTHER; t.outputs[1].script = s_user(); t.inputs[0].asset = OTHER;
    spend(LP_ADD).tx(t).accepts();
    let mut t = ok(); t.outputs.truncate(3); spend(LP_ADD).tx(t).accepts();
}

// ---------------------------------------------------------------- LP reserve remove

fn lpr_tx(l: u64, l_new: u64, user_asset: [u8; 32], u: u64) -> Tx {
    Tx {
        inputs: vec![
            inp(A0, 1_000_000, s_a(), 0),
            inp(A1, 4_000_000, s_b(), 1),
            inp(LP, l, s_lp(), 2),
            inp(user_asset, u, s_user(), 3),
        ],
        outputs: vec![out(A0, 900_000, s_a()), out(A1, 3_600_000, s_b()), out(LP, l_new, s_lp()), Output::fee(1_000)],
        index: 2,
        ..Default::default()
    }
}

#[test]
fn lp_remove_rules() {
    spend(LP_REMOVE).tx(lpr_tx(LRES, LRES + 200_000, LP, 200_000)).accepts();
    spend(LP_REMOVE).tx(lpr_tx(LRES, LRES + 200_000, LP, 500_000)).accepts(); // extra LP is change
    spend(LP_REMOVE).tx(lpr_tx(LRES, LRES + 200_000, LP, 199_999)).rejects();
    spend(LP_REMOVE).tx(lpr_tx(LRES, LRES, LP, 200_000)).rejects(); // strict l < l'
    spend(LP_REMOVE).tx(lpr_tx(LRES, LRES + 200_000, OTHER, 200_000)).rejects();
    // no premint cap: l' above L is accepted
    spend(LP_REMOVE).tx(lpr_tx(LRES, L + 5, LP, 2_000_005)).accepts();
    let mut t = lpr_tx(LRES, LRES + 200_000, LP, 200_000); t.outputs[2].asset = OTHER; spend(LP_REMOVE).tx(t).rejects();
    let mut t = lpr_tx(LRES, LRES + 200_000, LP, 200_000); t.outputs[2].script = s_user(); spend(LP_REMOVE).tx(t).rejects();
    let mut t = lpr_tx(LRES, LRES + 200_000, LP, 200_000); t.inputs.truncate(3); spend(LP_REMOVE).tx(t).rejects();
}
