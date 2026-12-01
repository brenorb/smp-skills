mod common;
use common::{Input, Output, Spend, Tx};

const CREATE: &str = include_str!("../simf/contract.simf");
const SWAP_A: &str = include_str!("../simf/swap_a.simf");
const SWAP_B: &str = include_str!("../simf/swap_b.simf");
const REMOVE_A: &str = include_str!("../simf/remove_a.simf");
const REMOVE_B: &str = include_str!("../simf/remove_b.simf");
const LP_ADD: &str = include_str!("../simf/lp_add.simf");
const LP_REMOVE: &str = include_str!("../simf/lp_remove.simf");

const ASSET0: [u8; 32] = [0x11; 32];
const ASSET1: [u8; 32] = [0x22; 32];
const LP: [u8; 32] = [0x33; 32];
const OTHER: [u8; 32] = [0x44; 32];
const PREMINT: u64 = 2_000_000_000_000_000;

fn lit(bytes: [u8; 32]) -> String {
    format!("0x{}", hex::encode(bytes))
}
fn script_a() -> Vec<u8> {
    vec![0xa0, 0x01]
}
fn script_b() -> Vec<u8> {
    vec![0xb0, 0x02]
}
fn script_lp() -> Vec<u8> {
    vec![0xc0, 0x03]
}
fn user() -> Vec<u8> {
    vec![0x52]
}
fn input(asset: [u8; 32], amount: u64, script: Vec<u8>) -> Input {
    Input { asset, amount, script, ..Default::default() }
}
fn output(asset: [u8; 32], amount: u64, script: Vec<u8>) -> Output {
    Output { asset, amount, script }
}

/// Superset of every compile parameter used by the seven predicates. Unused names are ignored.
/// Defaults: N=3, D=1000, F=997; positions A=0, B=1, LP reserve=2, user LP=3, outputs as in the request.
fn spend(source: &str) -> Spend<'static> {
    Spend::new(source)
        .param("ASSET0", &lit(ASSET0))
        .param("ASSET1", &lit(ASSET1))
        .param("LP_ASSET", &lit(LP))
        .param("PREMINT", &PREMINT.to_string())
        .param("FEE_N", "3")
        .param("FEE_D", "1000")
        .param("FEE_F", "997")
        .param("ISSUE_IN", "0")
        .param("IN_A", "0")
        .param("IN_B", "1")
        .param("IN_LP", "2")
        .param("IN_USER_LP", "3")
        .param("OUT_A", "0")
        .param("OUT_B", "1")
        .param("OUT_LP", "2")
}

// ---------- creation ----------

fn create_tx(d0: u64, d1: u64, m: u64) -> Tx {
    Tx {
        inputs: vec![Input { issuance: Some(PREMINT), ..Default::default() }],
        outputs: vec![
            output(ASSET0, d0, script_a()),
            output(ASSET1, d1, script_b()),
            output(LP, PREMINT.wrapping_sub(m), script_lp()),
            output(LP, m, user()),
        ],
        ..Default::default()
    }
}

fn create(d0: u64, d1: u64, m: u64) -> Spend<'static> {
    spend(CREATE).witness("M", &m.to_string()).tx(create_tx(d0, d1, m))
}

#[test]
fn create_accepts_exact_square_root() {
    create(1000, 4000, 2000).accepts();
}

#[test]
fn create_accepts_floor_square_root() {
    create(1000, 5000, 2236).accepts(); // floor(sqrt(5_000_000)) = 2236
}

#[test]
fn create_rejects_below_floor_square_root() {
    create(1000, 5000, 2235).rejects();
}

#[test]
fn create_rejects_above_floor_square_root() {
    create(1000, 5000, 2237).rejects();
}

#[test]
fn create_rejects_m_one_below_exact_root() {
    create(1000, 4000, 1999).rejects();
}

#[test]
fn create_rejects_m_one_above_exact_root() {
    create(1000, 4000, 2001).rejects();
}

#[test]
fn create_accepts_zero_deposit_and_zero_allocation() {
    // No positive-m or deposit check: 0*0 <= 0 < 1*1.
    create(0, 0, 0).accepts();
}

#[test]
fn create_rejects_max_m_by_upper_wrap() {
    // (m+1) mod 2^64 = 0, so the strict upper bound fails.
    create(1000, 4000, u64::MAX).rejects();
}

#[test]
fn create_accepts_out2_asset_unchecked() {
    let mut tx = create_tx(1000, 4000, 2000);
    tx.outputs[2].asset = OTHER;
    spend(CREATE).witness("M", "2000").tx(tx).accepts();
}

#[test]
fn create_rejects_wrong_issued_amount() {
    let mut tx = create_tx(1000, 4000, 2000);
    tx.inputs[0].issuance = Some(PREMINT - 1);
    spend(CREATE).witness("M", "2000").tx(tx).rejects();
}

#[test]
fn create_rejects_wrong_lp_output_amount() {
    let mut tx = create_tx(1000, 4000, 2000);
    tx.outputs[2].amount += 1;
    spend(CREATE).witness("M", "2000").tx(tx).rejects();
}

#[test]
fn create_rejects_missing_issuance_at_input0() {
    let mut tx = create_tx(1000, 4000, 2000);
    tx.inputs[0].issuance = None;
    spend(CREATE).witness("M", "2000").tx(tx).rejects();
}

#[test]
fn create_rejects_issuance_only_on_other_input() {
    let mut tx = create_tx(1000, 4000, 2000);
    tx.inputs[0].issuance = None;
    tx.inputs.push(Input { issuance: Some(PREMINT), ..Default::default() });
    spend(CREATE).witness("M", "2000").tx(tx).rejects();
}

#[test]
fn create_rejects_wrong_asset_on_output0() {
    let mut tx = create_tx(1000, 4000, 2000);
    tx.outputs[0].asset = OTHER;
    spend(CREATE).witness("M", "2000").tx(tx).rejects();
}

// ---------- pool A swap/add ----------
// r0 = 1_000_000 (current input), r1 = 1_000_000 (input 1), n0 = 1_100_000, n1 >= 999_701.

fn swap_a_tx(r0: u64, r1: u64, n0: u64, n1: u64) -> Tx {
    Tx {
        inputs: vec![input(ASSET0, r0, script_a()), input(ASSET1, r1, script_b())],
        outputs: vec![output(ASSET0, n0, script_a()), output(ASSET1, n1, user())],
        index: 0,
        ..Default::default()
    }
}

#[test]
fn swap_a_accepts_at_lower_boundary() {
    spend(SWAP_A).tx(swap_a_tx(1_000_000, 1_000_000, 1_100_000, 999_701)).accepts();
}

#[test]
fn swap_a_rejects_below_lower_boundary() {
    spend(SWAP_A).tx(swap_a_tx(1_000_000, 1_000_000, 1_100_000, 999_700)).rejects();
}

#[test]
fn swap_a_accepts_extra_outputs_and_other_output1_script() {
    let mut tx = swap_a_tx(1_000_000, 1_000_000, 1_100_000, 999_701);
    tx.outputs[1].script = script_lp(); // output1 script is not constrained
    tx.outputs.push(Output::fee(1_000));
    spend(SWAP_A).tx(tx).accepts();
}

#[test]
fn swap_a_rejects_wrong_output0_asset() {
    let mut tx = swap_a_tx(1_000_000, 1_000_000, 1_100_000, 999_701);
    tx.outputs[0].asset = OTHER;
    spend(SWAP_A).tx(tx).rejects();
}

#[test]
fn swap_a_rejects_wrong_output1_asset() {
    let mut tx = swap_a_tx(1_000_000, 1_000_000, 1_100_000, 999_701);
    tx.outputs[1].asset = OTHER;
    spend(SWAP_A).tx(tx).rejects();
}

#[test]
fn swap_a_rejects_output0_not_self_script() {
    let mut tx = swap_a_tx(1_000_000, 1_000_000, 1_100_000, 999_701);
    tx.outputs[0].script = user();
    spend(SWAP_A).tx(tx).rejects();
}

#[test]
fn swap_a_rejects_high_limb_in_r0_times_fee() {
    // r0 * F >= 2^64 gives a nonzero high limb.
    spend(SWAP_A).tx(swap_a_tx(1 << 63, 1, 1 << 63, 1)).rejects();
}

#[test]
fn swap_a_rejects_carry_in_fee_sum() {
    // r0*F = 17_946e15 and n0*N = 6e17; their low-limb sum carries past 2^64.
    spend(SWAP_A).tx(swap_a_tx(18_000_000_000_000_000, 1, 200_000_000_000_000_000, 1)).rejects();
}

// ---------- pool B swap/add ----------
// Executes at input 1 (reserve B). Input 0 is reserve A, output 0 is A, output 1 is B.

fn swap_b_tx(r0: u64, r1: u64, n0: u64, n1: u64) -> Tx {
    Tx {
        inputs: vec![input(ASSET0, r0, script_a()), input(ASSET1, r1, script_b())],
        outputs: vec![output(ASSET0, n0, user()), output(ASSET1, n1, script_b())],
        index: 1,
        ..Default::default()
    }
}

#[test]
fn swap_b_accepts_at_lower_boundary() {
    spend(SWAP_B).tx(swap_b_tx(1_000_000, 1_000_000, 999_701, 1_100_000)).accepts();
}

#[test]
fn swap_b_rejects_below_lower_boundary() {
    spend(SWAP_B).tx(swap_b_tx(1_000_000, 1_000_000, 999_700, 1_100_000)).rejects();
}

#[test]
fn swap_b_ignores_output0_script() {
    let mut tx = swap_b_tx(1_000_000, 1_000_000, 999_701, 1_100_000);
    tx.outputs[0].script = script_lp();
    spend(SWAP_B).tx(tx).accepts();
}

#[test]
fn swap_b_rejects_output1_not_self_script() {
    let mut tx = swap_b_tx(1_000_000, 1_000_000, 999_701, 1_100_000);
    tx.outputs[1].script = user();
    spend(SWAP_B).tx(tx).rejects();
}

#[test]
fn swap_b_rejects_wrong_output_asset() {
    let mut tx = swap_b_tx(1_000_000, 1_000_000, 999_701, 1_100_000);
    tx.outputs[0].asset = OTHER;
    spend(SWAP_B).tx(tx).rejects();
    let mut tx = swap_b_tx(1_000_000, 1_000_000, 999_701, 1_100_000);
    tx.outputs[1].asset = OTHER;
    spend(SWAP_B).tx(tx).rejects();
}

#[test]
fn swap_b_rejects_high_limb_in_r1_times_fee() {
    spend(SWAP_B).tx(swap_b_tx(1, 1 << 63, 1, 1 << 63)).rejects();
}

#[test]
fn swap_b_rejects_carry_in_fee_sum() {
    spend(SWAP_B).tx(swap_b_tx(1, 18_000_000_000_000_000, 1, 200_000_000_000_000_000)).rejects();
}

// ---------- pool A remove ----------
// Current input 0 = reserve A (r0 = 1_000_000); input 1 = reserve B; input 2 = LP reserve (l = 1e12);
// input 3 = user LP. Output 2 = LP reserve (l' = 2e12). With s = 2e15 - 1e12 and b = 1e12,
// p0 = floor(b*r0/s) = 500, so n0 = 999_500 is the only accepted reserve.

fn remove_a_tx(n0: u64, l_new: u64, user_lp_amount: u64, user_lp_asset: [u8; 32]) -> Tx {
    Tx {
        inputs: vec![
            input(ASSET0, 1_000_000, script_a()),
            input(ASSET1, 1_000_000, script_b()),
            input(LP, 1_000_000_000_000, script_lp()),
            input(user_lp_asset, user_lp_amount, user()),
        ],
        outputs: vec![
            output(ASSET0, n0, script_a()),
            output(ASSET1, 1_000_000, user()),
            output(LP, l_new, script_lp()),
            output(ASSET0, 1_000_000u64.saturating_sub(n0), user()),
        ],
        index: 0,
        ..Default::default()
    }
}

#[test]
fn remove_a_accepts_exact_floor_payout() {
    spend(REMOVE_A).tx(remove_a_tx(999_500, 2_000_000_000_000, 1_000_000_000_000, LP)).accepts();
}

#[test]
fn remove_a_rejects_one_below_floor_payout() {
    spend(REMOVE_A).tx(remove_a_tx(999_499, 2_000_000_000_000, 1_000_000_000_000, LP)).rejects();
}

#[test]
fn remove_a_rejects_one_above_floor_payout() {
    spend(REMOVE_A).tx(remove_a_tx(999_501, 2_000_000_000_000, 1_000_000_000_000, LP)).rejects();
}

#[test]
fn remove_a_requires_strict_reserve_decrease() {
    // b = 0 and n0 = r0: only the strict n0 < r0 check rejects.
    spend(REMOVE_A).tx(remove_a_tx(1_000_000, 1_000_000_000_000, 1_000_000_000_000, LP)).rejects();
}

#[test]
fn remove_a_does_not_inspect_user_lp_amount() {
    spend(REMOVE_A).tx(remove_a_tx(999_500, 2_000_000_000_000, 0, LP)).accepts();
}

#[test]
fn remove_a_rejects_user_lp_wrong_asset() {
    spend(REMOVE_A).tx(remove_a_tx(999_500, 2_000_000_000_000, 1_000_000_000_000, OTHER)).rejects();
}

#[test]
fn remove_a_rejects_output0_not_self_script() {
    let mut tx = remove_a_tx(999_500, 2_000_000_000_000, 1_000_000_000_000, LP);
    tx.outputs[0].script = user();
    spend(REMOVE_A).tx(tx).rejects();
}

#[test]
fn remove_a_rejects_wrong_output_asset() {
    let mut tx = remove_a_tx(999_500, 2_000_000_000_000, 1_000_000_000_000, LP);
    tx.outputs[1].asset = OTHER;
    spend(REMOVE_A).tx(tx).rejects();
}

// ---------- pool B remove ----------
// Current input 1 = reserve B (r1 = 1_000_000); input 0 = reserve A (read only).

fn remove_b_tx(n1: u64, l_new: u64, user_lp_amount: u64, user_lp_asset: [u8; 32]) -> Tx {
    Tx {
        inputs: vec![
            input(ASSET0, 1_000_000, script_a()),
            input(ASSET1, 1_000_000, script_b()),
            input(LP, 1_000_000_000_000, script_lp()),
            input(user_lp_asset, user_lp_amount, user()),
        ],
        outputs: vec![
            output(ASSET0, 1_000_000, user()),
            output(ASSET1, n1, script_b()),
            output(LP, l_new, script_lp()),
            output(ASSET1, 1_000_000u64.saturating_sub(n1), user()),
        ],
        index: 1,
        ..Default::default()
    }
}

#[test]
fn remove_b_accepts_exact_floor_payout() {
    spend(REMOVE_B).tx(remove_b_tx(999_500, 2_000_000_000_000, 1_000_000_000_000, LP)).accepts();
}

#[test]
fn remove_b_rejects_one_below_floor_payout() {
    spend(REMOVE_B).tx(remove_b_tx(999_499, 2_000_000_000_000, 1_000_000_000_000, LP)).rejects();
}

#[test]
fn remove_b_rejects_one_above_floor_payout() {
    spend(REMOVE_B).tx(remove_b_tx(999_501, 2_000_000_000_000, 1_000_000_000_000, LP)).rejects();
}

#[test]
fn remove_b_requires_strict_reserve_decrease() {
    spend(REMOVE_B).tx(remove_b_tx(1_000_000, 1_000_000_000_000, 1_000_000_000_000, LP)).rejects();
}

#[test]
fn remove_b_rejects_output1_not_self_script() {
    let mut tx = remove_b_tx(999_500, 2_000_000_000_000, 1_000_000_000_000, LP);
    tx.outputs[1].script = user();
    spend(REMOVE_B).tx(tx).rejects();
}

#[test]
fn remove_b_rejects_user_lp_wrong_asset() {
    spend(REMOVE_B).tx(remove_b_tx(999_500, 2_000_000_000_000, 1_000_000_000_000, OTHER)).rejects();
}

#[test]
fn remove_b_ignores_output0_script() {
    let mut tx = remove_b_tx(999_500, 2_000_000_000_000, 1_000_000_000_000, LP);
    tx.outputs[0].script = script_lp();
    spend(REMOVE_B).tx(tx).accepts();
}

// ---------- LP reserve add ----------
// Current input 2 = LP reserve (l = 1e15, so s = 2e15 - 1e15 = 1e15).
// Inputs 0/1 = reserves r0 = 1_000_000, r1 = 2_000_000.
// Deposit d0 = 100_000, d1 = 200_000 (exact ratio 2); m = 1e14 gives d0*s = m*r0 exactly.

fn lp_add_tx(m_lp_out: u64, n0: u64, n1: u64) -> Tx {
    // Keep l' as the reserve output; minted m goes to the depositor output 3.
    let l_new = 1_000_000_000_000_000u64.wrapping_sub(m_lp_out);
    Tx {
        inputs: vec![
            input(ASSET0, 1_000_000, script_a()),
            input(ASSET1, 2_000_000, script_b()),
            input(LP, 1_000_000_000_000_000, script_lp()),
        ],
        outputs: vec![
            output(ASSET0, n0, script_a()),
            output(ASSET1, n1, script_b()),
            output(LP, l_new, script_lp()),
            output(LP, m_lp_out, user()),
        ],
        index: 2,
        ..Default::default()
    }
}

#[test]
fn lp_add_accepts_exact_ratio_and_mint() {
    spend(LP_ADD).tx(lp_add_tx(100_000_000_000_000, 1_100_000, 2_200_000)).accepts();
}

#[test]
fn lp_add_accepts_floor_minus_one_when_ratio_integral() {
    // m = 1e14 - 1: m*r0 <= d0*s still holds and d0*s <= (m+1)*r0.
    spend(LP_ADD).tx(lp_add_tx(99_999_999_999_999, 1_100_000, 2_200_000)).accepts();
}

#[test]
fn lp_add_rejects_mint_one_above_bound() {
    spend(LP_ADD).tx(lp_add_tx(100_000_000_000_001, 1_100_000, 2_200_000)).rejects();
}

#[test]
fn lp_add_rejects_deposit1_one_above_floor_ratio() {
    spend(LP_ADD).tx(lp_add_tx(100_000_000_000_000, 1_100_000, 2_200_001)).rejects();
}

#[test]
fn lp_add_rejects_deposit1_one_below_floor_ratio() {
    spend(LP_ADD).tx(lp_add_tx(100_000_000_000_000, 1_100_000, 2_199_999)).rejects();
}

#[test]
fn lp_add_rejects_nonincreasing_reserve_lp() {
    // l' = l: m = 0 is not strictly less.
    let mut tx = lp_add_tx(100_000_000_000_000, 1_100_000, 2_200_000);
    tx.outputs[2].amount = 1_000_000_000_000_000;
    spend(LP_ADD).tx(tx).rejects();
}

#[test]
fn lp_add_rejects_wrong_lp_output_asset() {
    let mut tx = lp_add_tx(100_000_000_000_000, 1_100_000, 2_200_000);
    tx.outputs[2].asset = OTHER;
    spend(LP_ADD).tx(tx).rejects();
}

#[test]
fn lp_add_rejects_lp_output_not_self_script() {
    let mut tx = lp_add_tx(100_000_000_000_000, 1_100_000, 2_200_000);
    tx.outputs[2].script = user();
    spend(LP_ADD).tx(tx).rejects();
}

// ---------- LP reserve remove ----------
// Current input 2 = LP reserve (l = 1e12). Input 3 = user LP with amount u.

fn lp_remove_tx(l_new: u64, user_lp_amount: u64, user_lp_asset: [u8; 32]) -> Tx {
    Tx {
        inputs: vec![
            input(ASSET0, 1_000_000, script_a()),
            input(ASSET1, 1_000_000, script_b()),
            input(LP, 1_000_000_000_000, script_lp()),
            input(user_lp_asset, user_lp_amount, user()),
        ],
        outputs: vec![
            output(ASSET0, 1_000_000, script_a()),
            output(ASSET1, 1_000_000, script_b()),
            output(LP, l_new, script_lp()),
        ],
        index: 2,
        ..Default::default()
    }
}

#[test]
fn lp_remove_accepts_b_equal_to_user_amount() {
    spend(LP_REMOVE).tx(lp_remove_tx(1_500_000_000_000, 500_000_000_000, LP)).accepts();
}

#[test]
fn lp_remove_accepts_b_below_user_amount() {
    spend(LP_REMOVE).tx(lp_remove_tx(1_400_000_000_000, 500_000_000_000, LP)).accepts();
}

#[test]
fn lp_remove_rejects_b_one_above_user_amount() {
    spend(LP_REMOVE).tx(lp_remove_tx(1_500_000_000_001, 500_000_000_000, LP)).rejects();
}

#[test]
fn lp_remove_rejects_nonincreasing_reserve_lp() {
    spend(LP_REMOVE).tx(lp_remove_tx(1_000_000_000_000, 500_000_000_000, LP)).rejects();
}

#[test]
fn lp_remove_rejects_user_lp_wrong_asset() {
    spend(LP_REMOVE).tx(lp_remove_tx(1_500_000_000_000, 500_000_000_000, OTHER)).rejects();
}

#[test]
fn lp_remove_rejects_lp_output_wrong_asset() {
    let mut tx = lp_remove_tx(1_500_000_000_000, 500_000_000_000, LP);
    tx.outputs[2].asset = OTHER;
    spend(LP_REMOVE).tx(tx).rejects();
}

#[test]
fn lp_remove_rejects_lp_output_not_self_script() {
    let mut tx = lp_remove_tx(1_500_000_000_000, 500_000_000_000, LP);
    tx.outputs[2].script = user();
    spend(LP_REMOVE).tx(tx).rejects();
}

#[test]
fn lp_remove_rejects_missing_user_lp_input() {
    let mut tx = lp_remove_tx(1_500_000_000_000, 500_000_000_000, LP);
    tx.inputs.truncate(3);
    spend(LP_REMOVE).tx(tx).rejects();
}
