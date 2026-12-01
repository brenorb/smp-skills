mod common;
use common::{Input, Output, Spend, Tx};

const CONTRACT: &str = include_str!("../simf/contract.simf");

// Entry mains identical to the files in simf/.
const CREATE: &str = "fn main() { let m: u64 = witness::M; create_check(m); }";
const SWAP_A: &str = "fn main() { swap_a_check(); }";
const SWAP_B: &str = "fn main() { swap_b_check(); }";
const REMOVE_A: &str = "fn main() { remove_a_check(); }";
const REMOVE_B: &str = "fn main() { remove_b_check(); }";
const LP_ADD: &str = "fn main() { lp_add_check(); }";
const LP_REMOVE: &str = "fn main() { lp_remove_check(); }";

const ASSET0: [u8; 32] = [0xa0; 32];
const ASSET1: [u8; 32] = [0xa1; 32];
const LP: [u8; 32] = [0x1b; 32];
const OTHER: [u8; 32] = [0x77; 32];
const PREMINT: u64 = 2_000_000_000_000_000;
// LP reserve amount in pool-remove and LP-add tests: s = PREMINT - LP_RES = 1_000_000.
const LP_RES: u64 = PREMINT - 1_000_000;

fn hex32(b: [u8; 32]) -> String {
    format!("0x{}", hex::encode(b))
}

// Deployment parameters. Fee: N=3, D=1000, F=D-N=997.
fn base(main: &str) -> Spend<'static> {
    let source = format!("{CONTRACT}\n{main}");
    Spend::new(&source)
        .param("ASSET0", &hex32(ASSET0))
        .param("ASSET1", &hex32(ASSET1))
        .param("LP_ASSET", &hex32(LP))
        .param("PREMINT", "2000000000000000")
        .param("FEE_NUM", "3")
        .param("FEE_DEN", "1000")
        .param("FEE_DIFF", "997")
        .param("IDX_IN_A", "0")
        .param("IDX_IN_B", "1")
        .param("IDX_IN_LP", "2")
        .param("IDX_IN_USER_LP", "3")
        .param("IDX_OUT_A", "0")
        .param("IDX_OUT_B", "1")
        .param("IDX_OUT_LP", "2")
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

fn create_spend(m: u64, issued: u64, d0: u64, d1: u64, lp_out: u64) -> Spend<'static> {
    let t = Tx {
        index: 0,
        inputs: vec![Input { issuance: Some(issued), ..Default::default() }],
        outputs: vec![
            out(ASSET0, d0, 0x52),
            out(ASSET1, d1, 0x53),
            out(LP, lp_out, 0x54),
            out(LP, m, 0x55),
        ],
        ..Default::default()
    };
    base(CREATE).witness("M", &m.to_string()).tx(t)
}

#[test]
fn create_accepts_floor_sqrt_boundary() {
    // d0*d1 = 4e12, sqrt = 2e6 exactly.
    create_spend(2_000_000, PREMINT, 1_000_000, 4_000_000, PREMINT - 2_000_000).accepts();
}

#[test]
fn create_rejects_m_below_floor_sqrt() {
    create_spend(1_999_999, PREMINT, 1_000_000, 4_000_000, PREMINT - 1_999_999).rejects();
}

#[test]
fn create_rejects_m_above_floor_sqrt() {
    create_spend(2_000_001, PREMINT, 1_000_000, 4_000_000, PREMINT - 2_000_001).rejects();
}

#[test]
fn create_rejects_wrong_lp_change_amount() {
    create_spend(2_000_000, PREMINT, 1_000_000, 4_000_000, PREMINT - 2_000_000 + 1).rejects();
}

#[test]
fn create_rejects_wrong_issuance_amount() {
    create_spend(2_000_000, PREMINT - 1, 1_000_000, 4_000_000, PREMINT - 2_000_000).rejects();
}

#[test]
fn create_rejects_wrong_deposit_asset() {
    let mut s = create_spend(2_000_000, PREMINT, 1_000_000, 4_000_000, PREMINT - 2_000_000);
    s = s.tx(Tx {
        index: 0,
        inputs: vec![Input { issuance: Some(PREMINT), ..Default::default() }],
        outputs: vec![out(OTHER, 1_000_000, 0x52), out(ASSET1, 4_000_000, 0x53), out(LP, PREMINT - 2_000_000, 0x54)],
        ..Default::default()
    });
    s.rejects();
}

#[test]
fn create_accepts_any_asset_on_lp_output() {
    // Output2 asset is not checked; only its amount is.
    let t = Tx {
        index: 0,
        inputs: vec![Input { issuance: Some(PREMINT), ..Default::default() }],
        outputs: vec![out(ASSET0, 1_000_000, 0x52), out(ASSET1, 4_000_000, 0x53), out(OTHER, PREMINT - 2_000_000, 0x54)],
        ..Default::default()
    };
    base(CREATE).witness("M", "2000000").tx(t).accepts();
}

#[test]
fn create_accepts_zero_m_with_zero_product() {
    // No positive-m check: m=0 needs d0*d1 < 1.
    create_spend(0, PREMINT, 0, 5, PREMINT).accepts();
}

#[test]
fn create_rejects_max_m_wrapping_upper_bound() {
    // (m+1) mod 2^64 = 0, so the strict upper bound cannot hold.
    create_spend(u64::MAX, PREMINT, 1, 1, PREMINT.wrapping_sub(u64::MAX)).rejects();
}

#[test]
fn create_full_width_product_boundary() {
    // d0*d1 = 2^80 needs a full 128-bit product; sqrt = 2^40.
    let d = 1u64 << 40;
    create_spend(d, PREMINT, d, d, PREMINT - d).accepts();
    create_spend(d + 1, PREMINT, d, d, PREMINT - d - 1).rejects();
}

// ---------- pool A swap/add ----------

fn swap_a_tx(r0: u64, r1: u64, n0: u64, n1: u64) -> Tx {
    tx(0, vec![inp(ASSET0, r0, 0x51), inp(ASSET1, r1, 0x52)], vec![out(ASSET0, n0, 0x51), out(ASSET1, n1, 0x52)])
}

fn swap_a(t: Tx) -> Spend<'static> {
    base(SWAP_A).tx(t)
}

#[test]
fn swap_a_accepts_unchanged_reserves() {
    swap_a(swap_a_tx(1_000_000, 1_000_000, 1_000_000, 1_000_000)).accepts();
}

#[test]
fn swap_a_accepts_at_inequality_boundary() {
    // adjusted = 997e6 + 1_010_000*3 = 1_000_030_000; need adjusted*n1 >= 1e15.
    swap_a(swap_a_tx(1_000_000, 1_000_000, 1_010_000, 999_971)).accepts();
}

#[test]
fn swap_a_rejects_below_inequality_boundary() {
    swap_a(swap_a_tx(1_000_000, 1_000_000, 1_010_000, 999_970)).rejects();
}

#[test]
fn swap_a_rejects_output0_script_not_self() {
    let mut t = swap_a_tx(1_000_000, 1_000_000, 1_000_000, 1_000_000);
    t.outputs[0].script = vec![0x52];
    swap_a(t).rejects();
}

#[test]
fn swap_a_rejects_wrong_output_assets() {
    let mut t = swap_a_tx(1_000_000, 1_000_000, 1_000_000, 1_000_000);
    t.outputs[0].asset = OTHER;
    swap_a(t).rejects();
    let mut t = swap_a_tx(1_000_000, 1_000_000, 1_000_000, 1_000_000);
    t.outputs[1].asset = OTHER;
    swap_a(t).rejects();
}

#[test]
fn swap_a_rejects_high_limb_products() {
    // r0*F = 2^63 * 997 >= 2^64: the checked product must reject.
    swap_a(swap_a_tx(1 << 63, 1, 0, 1)).rejects();
    // n0*N = 2^63 * 3 >= 2^64.
    swap_a(swap_a_tx(1_000_000, 1_000_000, 1 << 63, 1)).rejects();
}

// ---------- pool B swap/add ----------

fn swap_b_tx(r0: u64, r1: u64, n0: u64, n1: u64) -> Tx {
    tx(1, vec![inp(ASSET0, r0, 0x52), inp(ASSET1, r1, 0x51)], vec![out(ASSET0, n0, 0x52), out(ASSET1, n1, 0x51)])
}

fn swap_b(t: Tx) -> Spend<'static> {
    base(SWAP_B).tx(t)
}

#[test]
fn swap_b_accepts_unchanged_reserves() {
    swap_b(swap_b_tx(1_000_000, 1_000_000, 1_000_000, 1_000_000)).accepts();
}

#[test]
fn swap_b_accepts_at_boundary_and_rejects_below() {
    // (r1*F + n1*N)*n0 = 1e15 at n0 = 1e6; one less must reject.
    swap_b(swap_b_tx(1_000_000, 1_000_000, 1_000_000, 1_000_000)).accepts();
    swap_b(swap_b_tx(1_000_000, 1_000_000, 999_999, 1_000_000)).rejects();
}

#[test]
fn swap_b_does_not_check_output0_script() {
    let mut t = swap_b_tx(1_000_000, 1_000_000, 1_000_000, 1_000_000);
    t.outputs[0].script = vec![0x99];
    swap_b(t).accepts();
}

#[test]
fn swap_b_rejects_output1_script_not_self() {
    let mut t = swap_b_tx(1_000_000, 1_000_000, 1_000_000, 1_000_000);
    t.outputs[1].script = vec![0x52];
    swap_b(t).rejects();
}

#[test]
fn swap_b_rejects_wrong_output_assets() {
    let mut t = swap_b_tx(1_000_000, 1_000_000, 1_000_000, 1_000_000);
    t.outputs[0].asset = OTHER;
    swap_b(t).rejects();
    let mut t = swap_b_tx(1_000_000, 1_000_000, 1_000_000, 1_000_000);
    t.outputs[1].asset = OTHER;
    swap_b(t).rejects();
}

#[test]
fn swap_b_rejects_high_limb_products() {
    swap_b(swap_b_tx(1, 1 << 63, 1, 1)).rejects();
}

// ---------- pool A remove ----------

// Pool A reserves 1e6, B sibling 1e6, LP reserve LP_RES, user LP input amount u.
fn remove_a_tx(n0: u64, lp_out: u64, user_asset: [u8; 32], user_amt: u64) -> Tx {
    tx(
        0,
        vec![
            inp(ASSET0, 1_000_000, 0x51),
            inp(ASSET1, 1_000_000, 0x52),
            inp(LP, LP_RES, 0x53),
            inp(user_asset, user_amt, 0x54),
        ],
        vec![out(ASSET0, n0, 0x51), out(ASSET1, 1_000_000, 0x52), out(LP, lp_out, 0x55)],
    )
}

fn remove_a(t: Tx) -> Spend<'static> {
    base(REMOVE_A).tx(t)
}

#[test]
fn remove_a_accepts_lower_boundary() {
    // p0 = 1e5, s = 1e6: b*r0 = 1e11 = p0*s.
    remove_a(remove_a_tx(900_000, LP_RES + 100_000, LP, 0)).accepts();
}

#[test]
fn remove_a_accepts_upper_boundary() {
    // b*r0 = 100_001e6 = (p0+1)*s.
    remove_a(remove_a_tx(900_000, LP_RES + 100_001, LP, 0)).accepts();
}

#[test]
fn remove_a_rejects_just_outside_bounds() {
    remove_a(remove_a_tx(900_000, LP_RES + 99_999, LP, 0)).rejects();
    remove_a(remove_a_tx(900_000, LP_RES + 100_002, LP, 0)).rejects();
}

#[test]
fn remove_a_does_not_check_user_lp_amount() {
    // Input3 amount is not inspected in this predicate.
    remove_a(remove_a_tx(900_000, LP_RES + 100_000, LP, 1)).accepts();
}

#[test]
fn remove_a_rejects_strict_n0_equality() {
    remove_a(remove_a_tx(1_000_000, LP_RES, LP, 0)).rejects();
}

#[test]
fn remove_a_rejects_wrong_user_lp_asset() {
    remove_a(remove_a_tx(900_000, LP_RES + 100_000, ASSET0, 0)).rejects();
}

#[test]
fn remove_a_rejects_output0_script_or_asset() {
    let mut t = remove_a_tx(900_000, LP_RES + 100_000, LP, 0);
    t.outputs[0].script = vec![0x52];
    remove_a(t).rejects();
    let mut t = remove_a_tx(900_000, LP_RES + 100_000, LP, 0);
    t.outputs[0].asset = OTHER;
    remove_a(t).rejects();
    let mut t = remove_a_tx(900_000, LP_RES + 100_000, LP, 0);
    t.outputs[1].asset = OTHER;
    remove_a(t).rejects();
}

// ---------- pool B remove ----------

// Pool B reserve 1e6 (self, input1), A sibling 1e6, LP reserve LP_RES.
fn remove_b_tx(n1: u64, lp_out: u64) -> Tx {
    tx(
        1,
        vec![
            inp(ASSET0, 1_000_000, 0x52),
            inp(ASSET1, 1_000_000, 0x51),
            inp(LP, LP_RES, 0x53),
            inp(LP, 0, 0x54),
        ],
        vec![out(ASSET0, 1_000_000, 0x52), out(ASSET1, n1, 0x51), out(LP, lp_out, 0x55)],
    )
}

fn remove_b(t: Tx) -> Spend<'static> {
    base(REMOVE_B).tx(t)
}

#[test]
fn remove_b_accepts_lower_boundary() {
    remove_b(remove_b_tx(900_000, LP_RES + 100_000)).accepts();
}

#[test]
fn remove_b_accepts_upper_boundary() {
    remove_b(remove_b_tx(900_000, LP_RES + 100_001)).accepts();
}

#[test]
fn remove_b_rejects_just_outside_bounds() {
    remove_b(remove_b_tx(900_000, LP_RES + 99_999)).rejects();
    remove_b(remove_b_tx(900_000, LP_RES + 100_002)).rejects();
}

#[test]
fn remove_b_rejects_strict_n1_equality() {
    remove_b(remove_b_tx(1_000_000, LP_RES)).rejects();
}

#[test]
fn remove_b_rejects_output1_script_or_asset() {
    let mut t = remove_b_tx(900_000, LP_RES + 100_000);
    t.outputs[1].script = vec![0x52];
    remove_b(t).rejects();
    let mut t = remove_b_tx(900_000, LP_RES + 100_000);
    t.outputs[0].asset = OTHER;
    remove_b(t).rejects();
}

#[test]
fn remove_b_does_not_require_output0_script() {
    let mut t = remove_b_tx(900_000, LP_RES + 100_000);
    t.outputs[0].script = vec![0x99];
    remove_b(t).accepts();
}

// ---------- LP reserve add ----------

// Pool reserves 1e6 / 2e6; LP reserve self input2 amount LP_RES (s = 1e6).
fn lp_add_tx(n0: u64, n1: u64, lp_self_out: u64, minted: u64) -> Tx {
    tx(
        2,
        vec![
            inp(ASSET0, 1_000_000, 0x52),
            inp(ASSET1, 2_000_000, 0x52),
            inp(LP, LP_RES, 0x51),
        ],
        vec![
            out(ASSET0, n0, 0x52),
            out(ASSET1, n1, 0x52),
            out(LP, lp_self_out, 0x51),
            out(LP, minted, 0x56),
        ],
    )
}

fn lp_add(t: Tx) -> Spend<'static> {
    base(LP_ADD).tx(t)
}

#[test]
fn lp_add_accepts_upper_mint_boundary() {
    // d0=1e5, s=1e6: m*r0 <= d0*s = 1e11 <= (m+1)*r0 -> m in {99_999, 100_000}.
    lp_add(lp_add_tx(1_100_000, 2_200_000, LP_RES - 100_000, 100_000)).accepts();
}

#[test]
fn lp_add_accepts_lower_mint_boundary() {
    lp_add(lp_add_tx(1_100_000, 2_200_000, LP_RES - 99_999, 99_999)).accepts();
}

#[test]
fn lp_add_rejects_outside_mint_bounds() {
    lp_add(lp_add_tx(1_100_000, 2_200_000, LP_RES - 99_998, 99_998)).rejects();
    lp_add(lp_add_tx(1_100_000, 2_200_000, LP_RES - 100_001, 100_001)).rejects();
}

#[test]
fn lp_add_rejects_non_proportional_deposit() {
    // d1 = 199_999: d0*r1 = 2e11 is not < (d1+1)*r0 = 2e11.
    lp_add(lp_add_tx(1_100_000, 2_199_999, LP_RES - 100_000, 100_000)).rejects();
}

#[test]
fn lp_add_rejects_mismatched_mint_with_deposit() {
    // Shrinking d0 to 5e4 breaks m*r0 <= d0*s for m = 1e5.
    lp_add(lp_add_tx(1_050_000, 2_200_000, LP_RES - 100_000, 100_000)).rejects();
}

#[test]
fn lp_add_rejects_non_decreasing_lp_reserve() {
    lp_add(lp_add_tx(1_100_000, 2_200_000, LP_RES, 0)).rejects();
}

#[test]
fn lp_add_rejects_wrong_lp_output_asset_or_script() {
    let mut t = lp_add_tx(1_100_000, 2_200_000, LP_RES - 100_000, 100_000);
    t.outputs[2].asset = OTHER;
    lp_add(t).rejects();
    let mut t = lp_add_tx(1_100_000, 2_200_000, LP_RES - 100_000, 100_000);
    t.outputs[2].script = vec![0x52];
    lp_add(t).rejects();
}

// ---------- LP reserve remove ----------

fn lp_remove_tx(lp_out: u64, user_asset: [u8; 32], user_amt: u64, lp_script: u8) -> Tx {
    tx(
        2,
        vec![
            inp(ASSET0, 1_000_000, 0x52),
            inp(ASSET1, 1_000_000, 0x52),
            inp(LP, LP_RES, 0x51),
            inp(user_asset, user_amt, 0x53),
        ],
        vec![
            out(ASSET0, 1_000_000, 0x52),
            out(ASSET1, 1_000_000, 0x52),
            Output { asset: LP, amount: lp_out, script: vec![lp_script] },
        ],
    )
}

fn lp_remove(t: Tx) -> Spend<'static> {
    base(LP_REMOVE).tx(t)
}

#[test]
fn lp_remove_accepts_b_equal_to_user_amount() {
    lp_remove(lp_remove_tx(LP_RES + 50_000, LP, 50_000, 0x51)).accepts();
}

#[test]
fn lp_remove_accepts_small_b() {
    lp_remove(lp_remove_tx(LP_RES + 1, LP, 50_000, 0x51)).accepts();
}

#[test]
fn lp_remove_rejects_b_above_user_amount() {
    lp_remove(lp_remove_tx(LP_RES + 50_001, LP, 50_000, 0x51)).rejects();
}

#[test]
fn lp_remove_rejects_non_strict_or_decreasing() {
    lp_remove(lp_remove_tx(LP_RES, LP, 50_000, 0x51)).rejects();
    lp_remove(lp_remove_tx(LP_RES - 1, LP, 50_000, 0x51)).rejects();
}

#[test]
fn lp_remove_rejects_wrong_user_asset() {
    lp_remove(lp_remove_tx(LP_RES + 50_000, ASSET0, 50_000, 0x51)).rejects();
}

#[test]
fn lp_remove_rejects_wrong_lp_output_script_or_asset() {
    lp_remove(lp_remove_tx(LP_RES + 50_000, LP, 50_000, 0x52)).rejects();
    let mut t = lp_remove_tx(LP_RES + 50_000, LP, 50_000, 0x51);
    t.outputs[2].asset = OTHER;
    lp_remove(t).rejects();
}
