//! Execution tests for the seven exchange predicates. Each test builds a real transaction
//! environment (see tests/common) and runs the compiled predicate on it.
mod common;
use common::{Input, Output, Spend, Tx};

const CREATE: &str = include_str!("../simf/contract.simf");
const SWAP_A: &str = include_str!("../simf/swap_a.simf");
const SWAP_B: &str = include_str!("../simf/swap_b.simf");
const REMOVE_A: &str = include_str!("../simf/remove_a.simf");
const REMOVE_B: &str = include_str!("../simf/remove_b.simf");
const LP_ADD: &str = include_str!("../simf/lp_add.simf");
const LP_REMOVE: &str = include_str!("../simf/lp_remove.simf");

/// Premint L.
const L: u64 = 2_000_000_000_000_000;
const ASSET0: u8 = 1;
const ASSET1: u8 = 2;
const LP: u8 = 3;
/// Scripts of the A pool, B pool and LP reserve inputs; OTHER is an unrelated script.
const S_A: &[u8] = &[0x51, 0xa0];
const S_B: &[u8] = &[0x51, 0xb0];
const S_L: &[u8] = &[0x51, 0xc0];
const OTHER: &[u8] = &[0x53];
/// LP reserve after returning 2e14 tokens when the reserve holds L-0 and 100/1000 is removed.
const BIG: u64 = 200_000_000_000_000;

fn h(byte: u8) -> String {
    format!("0x{}", hex::encode([byte; 32]))
}
fn inp(asset: u8, amount: u64, script: &[u8]) -> Input {
    Input { asset: [asset; 32], amount, script: script.to_vec(), ..Default::default() }
}
fn out(asset: u8, amount: u64, script: &[u8]) -> Output {
    Output { asset: [asset; 32], amount, script: script.to_vec() }
}
fn tx(inputs: Vec<Input>, outputs: Vec<Output>, index: usize) -> Tx {
    Tx { inputs, outputs, index, ..Default::default() }
}

// ---------- Parameter sets (fee 3/1000, so F = 997) ----------

fn create() -> Spend<'static> {
    Spend::new(CREATE)
        .param("ASSET0", &h(ASSET0))
        .param("ASSET1", &h(ASSET1))
        .param("PREMINT", &L.to_string())
        .param("ISSUE_IN", "0")
        .param("OUT_A", "0")
        .param("OUT_B", "1")
        .param("OUT_LP", "2")
}

fn swap_a() -> Spend<'static> {
    Spend::new(SWAP_A)
        .param("ASSET0", &h(ASSET0))
        .param("ASSET1", &h(ASSET1))
        .param("FEE_N", "3")
        .param("FEE_D", "1000")
        .param("FEE_F", "997")
        .param("IN_B", "1")
        .param("OUT_A", "0")
        .param("OUT_B", "1")
}

fn swap_b() -> Spend<'static> {
    Spend::new(SWAP_B)
        .param("ASSET0", &h(ASSET0))
        .param("ASSET1", &h(ASSET1))
        .param("FEE_N", "3")
        .param("FEE_D", "1000")
        .param("FEE_F", "997")
        .param("IN_A", "0")
        .param("OUT_A", "0")
        .param("OUT_B", "1")
}

/// Removal predicate for pool A (`sibling_is_b`) or pool B (sibling is pool A).
fn remove_a() -> Spend<'static> {
    Spend::new(REMOVE_A)
        .param("ASSET0", &h(ASSET0))
        .param("ASSET1", &h(ASSET1))
        .param("LP_ASSET", &h(LP))
        .param("PREMINT", &L.to_string())
        .param("IN_B", "1")
        .param("IN_LP", "2")
        .param("IN_USER_LP", "3")
        .param("OUT_A", "0")
        .param("OUT_B", "1")
        .param("OUT_LP", "2")
}

fn remove_b() -> Spend<'static> {
    Spend::new(REMOVE_B)
        .param("ASSET0", &h(ASSET0))
        .param("ASSET1", &h(ASSET1))
        .param("LP_ASSET", &h(LP))
        .param("PREMINT", &L.to_string())
        .param("IN_A", "0")
        .param("IN_LP", "2")
        .param("IN_USER_LP", "3")
        .param("OUT_A", "0")
        .param("OUT_B", "1")
        .param("OUT_LP", "2")
}

fn lp_add() -> Spend<'static> {
    Spend::new(LP_ADD)
        .param("LP_ASSET", &h(LP))
        .param("PREMINT", &L.to_string())
        .param("IN_A", "0")
        .param("IN_B", "1")
        .param("OUT_A", "0")
        .param("OUT_B", "1")
        .param("OUT_LP", "2")
}

fn lp_remove() -> Spend<'static> {
    Spend::new(LP_REMOVE)
        .param("LP_ASSET", &h(LP))
        .param("IN_USER_LP", "3")
        .param("OUT_LP", "2")
}

// ---------- Transactions ----------

/// Creation: issuance of L at input0, deposits d0/d1 at outputs 0/1, LP change at output 2.
fn create_tx(issued: u64, lp_change: u64, d0: u64, d1: u64) -> Tx {
    tx(
        vec![Input { issuance: Some(issued), ..Default::default() }],
        vec![out(ASSET0, d0, OTHER), out(ASSET1, d1, OTHER), out(LP, lp_change, OTHER)],
        0,
    )
}

/// Pool A swap: inputs (A reserve 1000, B reserve 1000), outputs (A new, B new).
fn swap_a_tx(n0: u64, n1: u64) -> Tx {
    tx(
        vec![inp(ASSET0, 1000, S_A), inp(ASSET1, 1000, S_B)],
        vec![out(ASSET0, n0, S_A), out(ASSET1, n1, OTHER)],
        0,
    )
}

/// Pool B swap: current input is pool B (index 1), outputs (A new, B new).
fn swap_b_tx(n0: u64, n1: u64) -> Tx {
    tx(
        vec![inp(ASSET0, 1000, S_A), inp(ASSET1, 1000, S_B)],
        vec![out(ASSET0, n0, OTHER), out(ASSET1, n1, S_B)],
        1,
    )
}

/// Pool removal layout: A reserve 1000, B reserve 1000, LP reserve (0 or 1000), user LP input.
/// Outputs: pool A, pool B, LP reserve.
fn remove_tx(index: usize, lp_in: u64, out_a: Output, out_b: Output, lp_new: u64, user_lp: Input) -> Tx {
    tx(
        vec![inp(ASSET0, 1000, S_A), inp(ASSET1, 1000, S_B), inp(LP, lp_in, S_L), user_lp],
        vec![out_a, out_b, out(LP, lp_new, S_L)],
        index,
    )
}

/// LP reserve add: LP reserve input L-1000 (s = 1000 outstanding), reserves 1000/1000.
fn lp_add_tx(n0: u64, n1: u64, lp_new: u64, lp_script: &[u8]) -> Tx {
    tx(
        vec![inp(ASSET0, 1000, OTHER), inp(ASSET1, 1000, OTHER), inp(LP, L - 1000, S_L)],
        vec![out(ASSET0, n0, OTHER), out(ASSET1, n1, OTHER), out(LP, lp_new, lp_script)],
        2,
    )
}

/// LP reserve removal: LP reserve input 1000, user LP input `user_amount` of `user_asset`.
fn lp_remove_tx(lp_new: u64, user_amount: u64, user_asset: u8) -> Tx {
    tx(
        vec![
            inp(ASSET0, 1000, OTHER),
            inp(ASSET1, 1000, OTHER),
            inp(LP, 1000, S_L),
            inp(user_asset, user_amount, OTHER),
        ],
        vec![out(ASSET0, 1000, OTHER), out(ASSET1, 1000, OTHER), out(LP, lp_new, S_L)],
        2,
    )
}

// ---------- 1. Creation ----------

#[test]
fn creation_accepts_exact_square_root() {
    // d0*d1 = 4_000_000 = 2000^2, so m = 2000 satisfies m^2 <= d0*d1 < 2001^2.
    create().witness("M", "2000").tx(create_tx(L, L - 2000, 1000, 4000)).accepts();
}

#[test]
fn creation_rejects_m_below_floor_sqrt() {
    // 1999 gives 4_000_000 < 2000^2 false, so the strict upper bound rejects.
    create().witness("M", "1999").tx(create_tx(L, L - 1999, 1000, 4000)).rejects();
}

#[test]
fn creation_rejects_m_above_floor_sqrt() {
    create().witness("M", "2001").tx(create_tx(L, L - 2001, 1000, 4000)).rejects();
}

#[test]
fn creation_rejects_wrong_issuance_amount() {
    create().witness("M", "2000").tx(create_tx(L - 1, L - 2000, 1000, 4000)).rejects();
}

#[test]
fn creation_rejects_missing_issuance() {
    let no_issuance = tx(
        vec![Input::default()],
        vec![out(ASSET0, 1000, OTHER), out(ASSET1, 4000, OTHER), out(LP, L - 2000, OTHER)],
        0,
    );
    create().witness("M", "2000").tx(no_issuance).rejects();
}

#[test]
fn creation_rejects_wrong_lp_change_amount() {
    create().witness("M", "2000").tx(create_tx(L, L - 1999, 1000, 4000)).rejects();
}

#[test]
fn creation_rejects_wrong_deposit_asset() {
    let bad = tx(
        vec![Input { issuance: Some(L), ..Default::default() }],
        vec![out(ASSET1, 1000, OTHER), out(ASSET1, 4000, OTHER), out(LP, L - 2000, OTHER)],
        0,
    );
    create().witness("M", "2000").tx(bad).rejects();
}

// ---------- 2. Pool A swap/add ----------

#[test]
fn swap_a_accepts_valid_swap() {
    // adjusted = 1000*997 + 1100*3 = 1_000_300; 1_000_300*1000 >= 1000*1000*1000.
    swap_a().tx(swap_a_tx(1100, 1000)).accepts();
}

#[test]
fn swap_a_rejects_insufficient_output_b() {
    // 1_000_300*999 < 1e9.
    swap_a().tx(swap_a_tx(1100, 999)).rejects();
}

#[test]
fn swap_a_rejects_output_a_script_change() {
    let t = tx(
        vec![inp(ASSET0, 1000, S_A), inp(ASSET1, 1000, S_B)],
        vec![out(ASSET0, 1100, OTHER), out(ASSET1, 1000, OTHER)],
        0,
    );
    swap_a().tx(t).rejects();
}

#[test]
fn swap_a_rejects_wrong_output_b_asset() {
    let t = tx(
        vec![inp(ASSET0, 1000, S_A), inp(ASSET1, 1000, S_B)],
        vec![out(ASSET0, 1100, S_A), out(LP, 1000, OTHER)],
        0,
    );
    swap_a().tx(t).rejects();
}

#[test]
fn swap_a_rejects_fee_product_high_limb() {
    // n0 * N = 2^63 * 3 exceeds 64 bits, so the checked fee helper rejects.
    swap_a().tx(swap_a_tx(1u64 << 63, 1000)).rejects();
}

// ---------- 3. Pool B swap/add ----------

#[test]
fn swap_b_accepts_valid_swap_without_output_a_script_check() {
    // adjusted = 1000*997 + 1100*3 = 1_000_300; 1_000_300*1000 >= 1e9. Output 0 script is OTHER.
    swap_b().tx(swap_b_tx(1000, 1100)).accepts();
}

#[test]
fn swap_b_rejects_insufficient_output_a() {
    swap_b().tx(swap_b_tx(999, 1100)).rejects();
}

#[test]
fn swap_b_rejects_output_b_script_change() {
    let t = tx(
        vec![inp(ASSET0, 1000, S_A), inp(ASSET1, 1000, S_B)],
        vec![out(ASSET0, 1000, OTHER), out(ASSET1, 1100, OTHER)],
        1,
    );
    swap_b().tx(t).rejects();
}

// ---------- 4. Pool A removal ----------

#[test]
fn remove_a_accepts_exact_payout_and_lp_return() {
    // Reserve A 1000 -> 900, p0 = 100, s = L - 0 = L, b = 2e14: p0*s = 2e17 = b*r0 <= 101*s.
    let user = inp(LP, 500, OTHER);
    remove_a()
        .tx(remove_tx(0, 0, out(ASSET0, 900, S_A), out(ASSET1, 1000, OTHER), BIG, user))
        .accepts();
}

#[test]
fn remove_a_rejects_lp_return_below_range() {
    let user = inp(LP, 500, OTHER);
    remove_a()
        .tx(remove_tx(0, 0, out(ASSET0, 900, S_A), out(ASSET1, 1000, OTHER), BIG - 1, user))
        .rejects();
}

#[test]
fn remove_a_rejects_lp_return_above_range() {
    let user = inp(LP, 500, OTHER);
    remove_a()
        .tx(remove_tx(0, 0, out(ASSET0, 900, S_A), out(ASSET1, 1000, OTHER), BIG + 2_000_000_000_001, user))
        .rejects();
}

#[test]
fn remove_a_rejects_non_strict_reserve_decrease() {
    let user = inp(LP, 500, OTHER);
    remove_a()
        .tx(remove_tx(0, 0, out(ASSET0, 1000, S_A), out(ASSET1, 1000, OTHER), BIG, user))
        .rejects();
}

#[test]
fn remove_a_rejects_wrong_user_lp_asset() {
    let user = inp(ASSET0, 500, OTHER);
    remove_a()
        .tx(remove_tx(0, 0, out(ASSET0, 900, S_A), out(ASSET1, 1000, OTHER), BIG, user))
        .rejects();
}

#[test]
fn remove_a_rejects_output_a_script_change() {
    let user = inp(LP, 500, OTHER);
    remove_a()
        .tx(remove_tx(0, 0, out(ASSET0, 900, OTHER), out(ASSET1, 1000, OTHER), BIG, user))
        .rejects();
}

// ---------- 5. Pool B removal ----------

#[test]
fn remove_b_accepts_exact_payout_and_ignores_output_a_script() {
    let user = inp(LP, 500, OTHER);
    remove_b()
        .tx(remove_tx(1, 0, out(ASSET0, 1000, OTHER), out(ASSET1, 900, S_B), BIG, user))
        .accepts();
}

#[test]
fn remove_b_rejects_lp_return_below_range() {
    let user = inp(LP, 500, OTHER);
    remove_b()
        .tx(remove_tx(1, 0, out(ASSET0, 1000, OTHER), out(ASSET1, 900, S_B), BIG - 1, user))
        .rejects();
}

#[test]
fn remove_b_rejects_non_strict_reserve_decrease() {
    let user = inp(LP, 500, OTHER);
    remove_b()
        .tx(remove_tx(1, 0, out(ASSET0, 1000, OTHER), out(ASSET1, 1000, S_B), BIG, user))
        .rejects();
}

#[test]
fn remove_b_rejects_output_b_script_change() {
    let user = inp(LP, 500, OTHER);
    remove_b()
        .tx(remove_tx(1, 0, out(ASSET0, 1000, OTHER), out(ASSET1, 900, OTHER), BIG, user))
        .rejects();
}

// ---------- 6. LP reserve add ----------

#[test]
fn lp_add_accepts_m_100() {
    lp_add().tx(lp_add_tx(1100, 1100, L - 1100, S_L)).accepts();
}

#[test]
fn lp_add_accepts_m_99_lower_end() {
    lp_add().tx(lp_add_tx(1100, 1100, L - 1099, S_L)).accepts();
}

#[test]
fn lp_add_rejects_m_too_large() {
    lp_add().tx(lp_add_tx(1100, 1100, L - 1101, S_L)).rejects();
}

#[test]
fn lp_add_rejects_m_too_small() {
    lp_add().tx(lp_add_tx(1100, 1100, L - 1098, S_L)).rejects();
}

#[test]
fn lp_add_rejects_unbalanced_deposit() {
    lp_add().tx(lp_add_tx(1100, 1101, L - 1100, S_L)).rejects();
}

#[test]
fn lp_add_rejects_non_decreasing_lp_reserve() {
    lp_add().tx(lp_add_tx(1100, 1100, L - 1000, S_L)).rejects();
}

#[test]
fn lp_add_rejects_lp_output_script_change() {
    lp_add().tx(lp_add_tx(1100, 1100, L - 1100, OTHER)).rejects();
}

// ---------- 7. LP reserve removal ----------

#[test]
fn lp_remove_accepts_b_covered_by_user_input() {
    // b = 1500 - 1000 = 500 <= u = 600.
    lp_remove().tx(lp_remove_tx(1500, 600, LP)).accepts();
}

#[test]
fn lp_remove_accepts_b_equal_user_input() {
    lp_remove().tx(lp_remove_tx(1500, 500, LP)).accepts();
}

#[test]
fn lp_remove_rejects_b_above_user_input() {
    lp_remove().tx(lp_remove_tx(1500, 499, LP)).rejects();
}

#[test]
fn lp_remove_rejects_non_strict_increase() {
    lp_remove().tx(lp_remove_tx(1000, 600, LP)).rejects();
}

#[test]
fn lp_remove_rejects_wrong_user_asset() {
    lp_remove().tx(lp_remove_tx(1500, 600, ASSET1)).rejects();
}
