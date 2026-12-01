mod common;

use common::{Input, Output, Spend, Tx};

const CREATE: &str = include_str!("../simf/contract.simf");
const SWAP_A: &str = include_str!("../simf/swap_a.simf");
const SWAP_B: &str = include_str!("../simf/swap_b.simf");
const REMOVE_A: &str = include_str!("../simf/remove_a.simf");
const REMOVE_B: &str = include_str!("../simf/remove_b.simf");
const LP_ADD: &str = include_str!("../simf/lp_add.simf");
const LP_REMOVE: &str = include_str!("../simf/lp_remove.simf");

// Premint L and the test assets. Fee: N=3, D=1000, F=997 (F = D - N).
const L: u64 = 2_000_000_000_000_000;
const A: u8 = 0xaa;
const B: u8 = 0xbb;
const LP: u8 = 0xcc;
const OTHER: u8 = 0x11;
const POOL_A: &[u8] = &[0xa0];
const POOL_B: &[u8] = &[0xb0];
const LP_SCRIPT: &[u8] = &[0xc0];
const USER: &[u8] = &[0x52];

fn asset(id: u8) -> String {
    format!("0x{}", hex::encode([id; 32]))
}

fn base<'a>(source: &str) -> Spend<'a> {
    Spend::new(source)
        .param("ASSET0", &asset(A))
        .param("ASSET1", &asset(B))
        .param("LP_ASSET", &asset(LP))
        .param("PREMINT", &L.to_string())
        .param("FEE_N", "3")
        .param("FEE_D", "1000")
        .param("FEE_F", "997")
        .param("IN_ISSUE", "0")
        .param("IN_A", "0")
        .param("IN_B", "1")
        .param("IN_LP", "2")
        .param("IN_USER_LP", "3")
        .param("OUT_A", "0")
        .param("OUT_B", "1")
        .param("OUT_LP", "2")
}

fn input(vout: u32, id: u8, amount: u64, script: &[u8]) -> Input {
    Input { vout, asset: [id; 32], amount, script: script.to_vec(), ..Default::default() }
}

fn output(id: u8, amount: u64, script: &[u8]) -> Output {
    Output { asset: [id; 32], amount, script: script.to_vec() }
}

fn tx(inputs: Vec<Input>, outputs: Vec<Output>, index: usize) -> Tx {
    Tx { inputs, outputs, index, ..Default::default() }
}

// ---------- creation ----------

fn create(d0: u64, d1: u64, lp_out: u64, issued: Option<u64>) -> Tx {
    let mut funding = input(0, OTHER, 100_000, USER);
    funding.issuance = issued;
    tx(
        vec![funding],
        vec![output(A, d0, POOL_A), output(B, d1, POOL_B), output(LP, lp_out, LP_SCRIPT)],
        0,
    )
}

fn create_m(d0: u64, d1: u64, m: u64) -> Spend<'static> {
    base(CREATE)
        .witness("M", &m.to_string())
        .tx(create(d0, d1, L - m, Some(L)))
}

#[test]
fn create_accepts_exact_floor_sqrt() {
    // d0*d1 = 4_000_000 = 2000^2, so m = 2000 is the unique value.
    create_m(1000, 4000, 2000).accepts();
}

#[test]
fn create_rejects_below_floor_sqrt() {
    create_m(1000, 4000, 1999).rejects();
}

#[test]
fn create_rejects_above_floor_sqrt() {
    create_m(1000, 4000, 2001).rejects();
}

#[test]
fn create_uses_full_128_bit_product() {
    // d0*d1 = 2^64 exactly; a wrapping u64 product would be 0.
    let m = 1u64 << 32;
    create_m(1 << 32, 1 << 32, m).accepts();
    create_m(1 << 32, 1 << 32, m - 1).rejects();
}

#[test]
fn create_rejects_without_issuance() {
    base(CREATE)
        .witness("M", "2000")
        .tx(create(1000, 4000, L - 2000, None))
        .rejects();
}

#[test]
fn create_rejects_issuance_not_premint() {
    base(CREATE)
        .witness("M", "2000")
        .tx(create(1000, 4000, L - 2000, Some(L - 1)))
        .rejects();
}

#[test]
fn create_rejects_wrong_lp_remainder_amount() {
    base(CREATE)
        .witness("M", "2000")
        .tx(create(1000, 4000, L - 2000 + 1, Some(L)))
        .rejects();
}

#[test]
fn create_does_not_check_output2_asset() {
    let mut t = create(1000, 4000, L - 2000, Some(L));
    t.outputs[2].asset = [OTHER; 32];
    base(CREATE).witness("M", "2000").tx(t).accepts();
}

#[test]
fn create_rejects_wrong_deposit_asset() {
    let mut t = create(1000, 4000, L - 2000, Some(L));
    t.outputs[0].asset = [OTHER; 32];
    base(CREATE).witness("M", "2000").tx(t).rejects();
}

// ---------- swap A / swap B ----------
// Reserves 1_000_000 / 1_000_000. Formula (r_s*F + n_s*N) * n_o >= (r_s*D) * r_o.
// Pool A boundary: n1 = 999_971 accepted, 999_970 rejected (n0 = 1_010_000).

fn swap_a(n0: u64, n1: u64) -> Tx {
    tx(
        vec![input(0, A, 1_000_000, POOL_A), input(1, B, 1_000_000, POOL_B)],
        vec![output(A, n0, POOL_A), output(B, n1, POOL_B), output(B, 9_999, USER)],
        0,
    )
}

fn swap_b(n0: u64, n1: u64) -> Tx {
    tx(
        vec![input(0, A, 1_000_000, POOL_A), input(1, B, 1_000_000, POOL_B)],
        vec![output(A, n0, POOL_A), output(B, n1, POOL_B), output(A, 9_999, USER)],
        1,
    )
}

#[test]
fn swap_a_accepts_at_boundary() {
    base(SWAP_A).tx(swap_a(1_010_000, 999_971)).accepts();
}

#[test]
fn swap_a_accepts_above_boundary() {
    base(SWAP_A).tx(swap_a(1_010_000, 1_000_000)).accepts();
}

#[test]
fn swap_a_rejects_below_boundary() {
    base(SWAP_A).tx(swap_a(1_010_000, 999_970)).rejects();
}

#[test]
fn swap_a_rejects_wrong_output0_script() {
    let mut t = swap_a(1_010_000, 999_971);
    t.outputs[0].script = USER.to_vec();
    base(SWAP_A).tx(t).rejects();
}

#[test]
fn swap_a_ignores_output1_script() {
    let mut t = swap_a(1_010_000, 999_971);
    t.outputs[1].script = USER.to_vec();
    base(SWAP_A).tx(t).accepts();
}

#[test]
fn swap_a_rejects_wrong_output_asset() {
    let mut t = swap_a(1_010_000, 999_971);
    t.outputs[0].asset = [B; 32];
    base(SWAP_A).tx(t).rejects();
}

#[test]
fn swap_a_amount_read_ignores_sibling_asset() {
    let mut t = swap_a(1_010_000, 999_971);
    t.inputs[1].asset = [OTHER; 32];
    base(SWAP_A).tx(t).accepts();
}

#[test]
fn swap_a_rejects_high_limb_product() {
    // r0 * F overflows 64 bits.
    let mut t = swap_a(1_010_000, 999_971);
    t.inputs[0].amount = 1 << 63;
    base(SWAP_A).tx(t).rejects();
}

#[test]
fn swap_a_rejects_addition_carry() {
    // low64(r0*F) + low64(n0*N) carries past 2^64.
    let r0 = (u64::MAX - 999) / 997;
    let mut t = swap_a(1000, 1_000_000);
    t.inputs[0].amount = r0;
    t.outputs[0].amount = 1000;
    base(SWAP_A).tx(t).rejects();
}

#[test]
fn swap_b_accepts_at_boundary() {
    base(SWAP_B).tx(swap_b(999_971, 1_010_000)).accepts();
}

#[test]
fn swap_b_rejects_below_boundary() {
    base(SWAP_B).tx(swap_b(999_970, 1_010_000)).rejects();
}

#[test]
fn swap_b_ignores_output0_script() {
    let mut t = swap_b(999_971, 1_010_000);
    t.outputs[0].script = USER.to_vec();
    base(SWAP_B).tx(t).accepts();
}

#[test]
fn swap_b_rejects_wrong_output1_script() {
    let mut t = swap_b(999_971, 1_010_000);
    t.outputs[1].script = USER.to_vec();
    base(SWAP_B).tx(t).rejects();
}

#[test]
fn swap_b_rejects_wrong_output_asset() {
    let mut t = swap_b(999_971, 1_010_000);
    t.outputs[1].asset = [A; 32];
    base(SWAP_B).tx(t).rejects();
}

// ---------- remove A / remove B ----------
// Reserve 1000 (current), n = 600 so p = 400; s = 100; b must satisfy 40000 <= 1000*b <= 40100.

fn remove_a(n0: u64, b: u64) -> Tx {
    tx(
        vec![
            input(0, A, 1000, POOL_A),
            input(1, B, 5000, POOL_B),
            input(2, LP, L - 100, LP_SCRIPT),
            input(3, LP, 1000, USER),
        ],
        vec![
            output(A, n0, POOL_A),
            output(B, 5000, POOL_B),
            output(LP, L - 100 + b, LP_SCRIPT),
            output(A, 400, USER),
        ],
        0,
    )
}

fn remove_b(n1: u64, b: u64) -> Tx {
    tx(
        vec![
            input(0, A, 5000, POOL_A),
            input(1, B, 1000, POOL_B),
            input(2, LP, L - 100, LP_SCRIPT),
            input(3, LP, 1000, USER),
        ],
        vec![
            output(A, 5000, POOL_A),
            output(B, n1, POOL_B),
            output(LP, L - 100 + b, LP_SCRIPT),
            output(B, 400, USER),
        ],
        1,
    )
}

#[test]
fn remove_a_accepts_exact_lower_bound() {
    base(REMOVE_A).tx(remove_a(600, 40)).accepts();
}

#[test]
fn remove_a_rejects_below_lower_bound() {
    base(REMOVE_A).tx(remove_a(600, 39)).rejects();
}

#[test]
fn remove_a_rejects_above_upper_bound() {
    base(REMOVE_A).tx(remove_a(600, 41)).rejects();
}

#[test]
fn remove_a_requires_strict_reserve_decrease() {
    // n0 = r0 and b = 0 satisfies both LP bounds, so only the strict check rejects.
    base(REMOVE_A).tx(remove_a(1000, 0)).rejects();
}

#[test]
fn remove_a_rejects_wrong_lp_asset_on_input3() {
    let mut t = remove_a(600, 40);
    t.inputs[3].asset = [OTHER; 32];
    base(REMOVE_A).tx(t).rejects();
}

#[test]
fn remove_a_rejects_wrong_output0_script() {
    let mut t = remove_a(600, 40);
    t.outputs[0].script = USER.to_vec();
    base(REMOVE_A).tx(t).rejects();
}

#[test]
fn remove_a_ignores_sibling_reserve_amount() {
    let mut t = remove_a(600, 40);
    t.inputs[1].amount = 7;
    base(REMOVE_A).tx(t).accepts();
}

#[test]
fn remove_b_accepts_exact_lower_bound() {
    base(REMOVE_B).tx(remove_b(600, 40)).accepts();
}

#[test]
fn remove_b_rejects_below_lower_bound() {
    base(REMOVE_B).tx(remove_b(600, 39)).rejects();
}

#[test]
fn remove_b_rejects_above_upper_bound() {
    base(REMOVE_B).tx(remove_b(600, 41)).rejects();
}

#[test]
fn remove_b_requires_strict_reserve_decrease() {
    base(REMOVE_B).tx(remove_b(1000, 0)).rejects();
}

#[test]
fn remove_b_rejects_wrong_output1_script() {
    let mut t = remove_b(600, 40);
    t.outputs[1].script = USER.to_vec();
    base(REMOVE_B).tx(t).rejects();
}

// ---------- LP reserve add ----------
// Reserves r0=1000, r1=5000. Current LP = L - 10_000, so s = 10_000.
// Deposit d0 = 100 gives d1 = 500 exactly; m = 1000 is the boundary (m*r0 = d0*s = 1e6).

fn lp_add(n1: u64, m: u64) -> Tx {
    tx(
        vec![
            input(0, A, 1000, POOL_A),
            input(1, B, 5000, POOL_B),
            input(2, LP, L - 10_000, LP_SCRIPT),
        ],
        vec![
            output(A, 1100, POOL_A),
            output(B, n1, POOL_B),
            output(LP, L - 10_000 - m, LP_SCRIPT),
            output(LP, m, USER),
        ],
        2,
    )
}

#[test]
fn lp_add_accepts_exact_deposit_ratio() {
    base(LP_ADD).tx(lp_add(5500, 1000)).accepts();
}

#[test]
fn lp_add_rejects_deposit_below_ratio() {
    base(LP_ADD).tx(lp_add(5499, 1000)).rejects();
}

#[test]
fn lp_add_rejects_deposit_above_ratio() {
    base(LP_ADD).tx(lp_add(5501, 1000)).rejects();
}

#[test]
fn lp_add_accepts_floor_minus_one_mint() {
    // d0*s / r0 is integral (1000), so m = 999 is also allowed.
    base(LP_ADD).tx(lp_add(5500, 999)).accepts();
}

#[test]
fn lp_add_rejects_mint_below_lower_bound() {
    base(LP_ADD).tx(lp_add(5500, 998)).rejects();
}

#[test]
fn lp_add_rejects_mint_above_upper_bound() {
    base(LP_ADD).tx(lp_add(5500, 1001)).rejects();
}

#[test]
fn lp_add_requires_positive_lp_decrease() {
    base(LP_ADD).tx(lp_add(5500, 0)).rejects();
}

#[test]
fn lp_add_ignores_pool_output_asset() {
    let mut t = lp_add(5500, 1000);
    t.outputs[0].asset = [OTHER; 32];
    base(LP_ADD).tx(t).accepts();
}

#[test]
fn lp_add_rejects_wrong_lp_script() {
    let mut t = lp_add(5500, 1000);
    t.outputs[2].script = USER.to_vec();
    base(LP_ADD).tx(t).rejects();
}

// ---------- LP reserve remove ----------

fn lp_remove(b: u64, u: u64) -> Tx {
    tx(
        vec![
            input(0, A, 1000, POOL_A),
            input(1, B, 5000, POOL_B),
            input(2, LP, L - 10_000, LP_SCRIPT),
            input(3, LP, u, USER),
        ],
        vec![
            output(A, 1000, POOL_A),
            output(B, 5000, POOL_B),
            output(LP, L - 10_000 + b, LP_SCRIPT),
        ],
        2,
    )
}

#[test]
fn lp_remove_accepts_b_equal_to_user_amount() {
    base(LP_REMOVE).tx(lp_remove(5, 5)).accepts();
}

#[test]
fn lp_remove_accepts_b_below_user_amount() {
    base(LP_REMOVE).tx(lp_remove(5, 10)).accepts();
}

#[test]
fn lp_remove_rejects_b_above_user_amount() {
    base(LP_REMOVE).tx(lp_remove(5, 4)).rejects();
}

#[test]
fn lp_remove_requires_strict_increase() {
    base(LP_REMOVE).tx(lp_remove(0, 5)).rejects();
}

#[test]
fn lp_remove_rejects_wrong_input3_asset() {
    let mut t = lp_remove(5, 5);
    t.inputs[3].asset = [OTHER; 32];
    base(LP_REMOVE).tx(t).rejects();
}

#[test]
fn lp_remove_rejects_wrong_lp_script() {
    let mut t = lp_remove(5, 5);
    t.outputs[2].script = USER.to_vec();
    base(LP_REMOVE).tx(t).rejects();
}
