mod common;
use common::{Input, Output, Spend, Tx};

const CREATE: &str = include_str!("../simf/contract.simf");
const SWAP_A: &str = include_str!("../simf/swap_a.simf");
const SWAP_B: &str = include_str!("../simf/swap_b.simf");
const REMOVE_A: &str = include_str!("../simf/remove_a.simf");
const REMOVE_B: &str = include_str!("../simf/remove_b.simf");
const LP_ADD: &str = include_str!("../simf/lp_add.simf");
const LP_REMOVE: &str = include_str!("../simf/lp_remove.simf");

const L: u64 = 2_000_000_000_000_000;
const A0: [u8; 32] = [0xa0; 32];
const A1: [u8; 32] = [0xa1; 32];
const LP: [u8; 32] = [0x1b; 32];
const OTHER: [u8; 32] = [0x77; 32];

fn sa() -> Vec<u8> { vec![0x51, 0x0a] }
fn sb() -> Vec<u8> { vec![0x51, 0x0b] }
fn slp() -> Vec<u8> { vec![0x51, 0x0c] }
fn user() -> Vec<u8> { vec![0x51, 0x0d] }

fn lit(b: [u8; 32]) -> String { format!("0x{}", hex::encode(b)) }

fn inp(txid: u8, asset: [u8; 32], amount: u64, script: Vec<u8>) -> Input {
    Input { txid: [txid; 32], asset, amount, script, ..Default::default() }
}
fn out(asset: [u8; 32], amount: u64, script: Vec<u8>) -> Output {
    Output { asset, amount, script }
}

fn with_positions<'a>(s: Spend<'a>) -> Spend<'a> {
    s.param("INPUT_A", "0").param("INPUT_B", "1").param("INPUT_LP", "2").param("INPUT_USER_LP", "3")
        .param("OUTPUT_A", "0").param("OUTPUT_B", "1").param("OUTPUT_LP", "2")
}

// ---------------------------------------------------------------- creation

fn create_tx(d0: u64, d1: u64, lp_rest: u64, issue: Option<u64>) -> Tx {
    Tx {
        inputs: vec![Input { issuance: issue, ..Default::default() }],
        outputs: vec![
            out(A0, d0, sa()), out(A1, d1, sb()), out(LP, lp_rest, slp()),
            out(LP, 0, user()), Output::fee(1_000),
        ],
        ..Default::default()
    }
}

fn create<'a>(m: u64, tx: Tx) -> Spend<'a> {
    Spend::new(CREATE)
        .param("ASSET0", &lit(A0)).param("ASSET1", &lit(A1)).param("PREMINT", &L.to_string())
        .param("OUTPUT_A", "0").param("OUTPUT_B", "1").param("OUTPUT_LP", "2")
        .param("ISSUANCE_INPUT", "0")
        .witness("M", &m.to_string())
        .tx(tx)
}

#[test]
fn creation_accepts_exact_sqrt() {
    create(2_000_000, create_tx(1_000_000, 4_000_000, L - 2_000_000, Some(L))).accepts();
    // floor sqrt of non-square: sqrt(6) -> 2
    create(2, create_tx(2, 3, L - 2, Some(L))).accepts();
    // No positive-m / deposit check: m = 0 with empty deposits.
    create(0, create_tx(0, 0, L, Some(L))).accepts();
    // output2 asset is not checked.
    let mut tx = create_tx(1_000_000, 4_000_000, L - 2_000_000, Some(L));
    tx.outputs[2].asset = OTHER;
    create(2_000_000, tx).accepts();
}

#[test]
fn creation_rejects_wrong_m_or_amounts() {
    create(1_999_999, create_tx(1_000_000, 4_000_000, L - 1_999_999, Some(L))).rejects();
    create(2_000_001, create_tx(1_000_000, 4_000_000, L - 2_000_001, Some(L))).rejects();
    create(3, create_tx(2, 3, L - 3, Some(L))).rejects();
    // output2 amount must be L - m
    create(2_000_000, create_tx(1_000_000, 4_000_000, L - 1_999_999, Some(L))).rejects();
    // issuance quantity must equal L; absence rejects
    create(2_000_000, create_tx(1_000_000, 4_000_000, L - 2_000_000, Some(L - 1))).rejects();
    create(2_000_000, create_tx(1_000_000, 4_000_000, L - 2_000_000, None)).rejects();
}

#[test]
fn creation_rejects_wrong_assets() {
    let mut tx = create_tx(1_000_000, 4_000_000, L - 2_000_000, Some(L));
    tx.outputs[0].asset = A1;
    create(2_000_000, tx).rejects();
    let mut tx = create_tx(1_000_000, 4_000_000, L - 2_000_000, Some(L));
    tx.outputs[1].asset = A0;
    create(2_000_000, tx).rejects();
}

#[test]
fn creation_plus_one_wraps() {
    // m = 2^64-1, d0 = d1 = 2^64-1: m*m == d0*d1, but (m+1) mod 2^64 = 0 so the strict
    // upper bound 0 rejects (checked arithmetic would accept). output2 = (L-m) mod 2^64 = L+1.
    create(u64::MAX, create_tx(u64::MAX, u64::MAX, L + 1, Some(L))).rejects();
}

// ---------------------------------------------------------------- swaps

fn swap_params<'a>(s: Spend<'a>) -> Spend<'a> {
    with_positions(s)
        .param("ASSET0", &lit(A0)).param("ASSET1", &lit(A1))
        .param("N", "997").param("D", "1000").param("F", "3")
}

fn swap_tx(n0: u64, n1: u64, index: usize) -> Tx {
    Tx {
        inputs: vec![
            inp(1, A0, 1_000_000, sa()), inp(2, A1, 2_000_000, sb()), inp(3, A0, 50_000, user()),
        ],
        outputs: vec![
            out(A0, n0, sa()), out(A1, n1, sb()), out(A1, 2_000_000 - n1, user()), Output::fee(1_000),
        ],
        index,
        ..Default::default()
    }
}

#[test]
fn swap_a_boundary() {
    // pay 10_000 A, floor output 19_743 B
    swap_params(Spend::new(SWAP_A)).tx(swap_tx(1_010_000, 1_980_257, 0)).accepts();
    swap_params(Spend::new(SWAP_A)).tx(swap_tx(1_010_000, 1_980_256, 0)).rejects();
    // no direction guard: reserves unchanged, or only B growing, are accepted
    swap_params(Spend::new(SWAP_A)).tx(swap_tx(1_000_000, 2_000_000, 0)).accepts();
}

#[test]
fn swap_a_checks() {
    let mut tx = swap_tx(1_010_000, 1_980_257, 0);
    tx.outputs[0].script = user();
    swap_params(Spend::new(SWAP_A)).tx(tx).rejects();
    let mut tx = swap_tx(1_010_000, 1_980_257, 0);
    tx.outputs[0].asset = OTHER;
    swap_params(Spend::new(SWAP_A)).tx(tx).rejects();
    let mut tx = swap_tx(1_010_000, 1_980_257, 0);
    tx.outputs[1].asset = OTHER;
    swap_params(Spend::new(SWAP_A)).tx(tx).rejects();
    // output1 script is not required, sibling input asset not checked
    let mut tx = swap_tx(1_010_000, 1_980_257, 0);
    tx.outputs[1].script = user();
    tx.inputs[1].asset = OTHER;
    swap_params(Spend::new(SWAP_A)).tx(tx).accepts();
}

#[test]
fn swap_a_no_current_index_check() {
    // pool A UTXO executing at index 2 (amount 1_000_000 there) still accepted
    let mut tx = swap_tx(1_010_000, 1_980_257, 2);
    tx.inputs[2] = inp(3, A0, 1_000_000, sa());
    swap_params(Spend::new(SWAP_A)).tx(tx).accepts();
}

#[test]
fn swap_fee_helper_overflow_rejects() {
    // r0*F high limb nonzero
    swap_params(Spend::new(SWAP_A)).param("F", "9223372036854775808")
        .tx(swap_tx(1_010_000, 1_980_257, 0)).rejects();
    // r0*D high limb nonzero
    swap_params(Spend::new(SWAP_A)).param("D", "9223372036854775808")
        .tx(swap_tx(1_010_000, 1_980_257, 0)).rejects();
    // low limbs fit but their sum carries
    swap_params(Spend::new(SWAP_A)).param("F", "18446744073709")
        .tx(swap_tx(1_010_000, 1_980_257, 0)).rejects();
    // control: big F without carry and generous outputs accepted (F=D-N not verified)
    swap_params(Spend::new(SWAP_A)).param("F", "18446744000000")
        .tx(swap_tx(1_010_000, 1_980_257, 0)).accepts();
}

#[test]
fn swap_b_boundary_and_checks() {
    // pay 20_000 B, floor output 9_871 A
    let tx = |n0: u64, n1: u64| Tx {
        inputs: vec![inp(1, A0, 1_000_000, sa()), inp(2, A1, 2_000_000, sb())],
        outputs: vec![out(A0, n0, sa()), out(A1, n1, sb()), out(A0, 1_000_000 - n0, user()), Output::fee(1_000)],
        index: 1,
        ..Default::default()
    };
    swap_params(Spend::new(SWAP_B)).tx(tx(990_129, 2_020_000)).accepts();
    swap_params(Spend::new(SWAP_B)).tx(tx(990_128, 2_020_000)).rejects();
    let mut t = tx(990_129, 2_020_000);
    t.outputs[1].script = user();
    swap_params(Spend::new(SWAP_B)).tx(t).rejects();
    let mut t = tx(990_129, 2_020_000);
    t.outputs[0].script = user(); // output0 script not required
    swap_params(Spend::new(SWAP_B)).tx(t).accepts();
    let mut t = tx(990_129, 2_020_000);
    t.outputs[1].asset = A0;
    swap_params(Spend::new(SWAP_B)).tx(t).rejects();
    let mut t = tx(990_129, 2_020_000);
    t.inputs.remove(0); // sibling r0 input missing; executing input now index 0
    t.index = 0;
    swap_params(Spend::new(SWAP_B)).tx(t).rejects();
}

// ---------------------------------------------------------------- removals

const S: u64 = 2_000_000; // outstanding LP supply
const LRES: u64 = L - S;

fn remove_tx(n0: u64, n1: u64, b: u64, index: usize) -> Tx {
    Tx {
        inputs: vec![
            inp(1, A0, 1_000_000, sa()), inp(2, A1, 4_000_000, sb()),
            inp(3, LP, LRES, slp()), inp(4, LP, 1_000_000, user()),
        ],
        outputs: vec![
            out(A0, n0, sa()), out(A1, n1, sb()), out(LP, LRES.wrapping_add(b), slp()),
            out(A0, 1_000_000 - n0, user()), Output::fee(1_000),
        ],
        index,
        ..Default::default()
    }
}

fn remove_params<'a>(s: Spend<'a>) -> Spend<'a> {
    with_positions(s)
        .param("ASSET0", &lit(A0)).param("ASSET1", &lit(A1)).param("LP_ASSET", &lit(LP))
        .param("PREMINT", &L.to_string())
}

#[test]
fn remove_a_bounds() {
    let ok = |p0: u64, b: u64| remove_params(Spend::new(REMOVE_A)).tx(remove_tx(1_000_000 - p0, 4_000_000, b, 0));
    ok(250_000, 500_000).accepts(); // exact floor
    ok(249_999, 500_000).accepts(); // floor-1 allowed at integral ratio
    ok(250_001, 500_000).rejects();
    ok(166_666, 333_333).accepts(); // floor of 166_666.5
    ok(166_667, 333_333).rejects(); // ceil rejected
    ok(166_665, 333_333).rejects();
    ok(0, 0).rejects(); // strict n0 < r0
}

#[test]
fn remove_a_checks() {
    let base = || remove_tx(750_000, 4_000_000, 500_000, 0);
    let mut t = base(); t.inputs[3].asset = OTHER;
    remove_params(Spend::new(REMOVE_A)).tx(t).rejects();
    let mut t = base(); t.outputs[0].script = user();
    remove_params(Spend::new(REMOVE_A)).tx(t).rejects();
    let mut t = base(); t.outputs[1].asset = OTHER;
    remove_params(Spend::new(REMOVE_A)).tx(t).rejects();
    let mut t = base(); t.inputs.truncate(3);
    remove_params(Spend::new(REMOVE_A)).tx(t).rejects();
    // not checked: user LP amount, LP reserve output asset/script, output1 script
    let mut t = base();
    t.inputs[3].amount = 1;
    t.outputs[2].asset = OTHER;
    t.outputs[2].script = user();
    t.outputs[1].script = user();
    remove_params(Spend::new(REMOVE_A)).tx(t).accepts();
}

#[test]
fn remove_b_bounds_and_checks() {
    let ok = |p1: u64, b: u64| remove_params(Spend::new(REMOVE_B)).tx(remove_tx(1_000_000, 4_000_000 - p1, b, 1));
    ok(1_000_000, 500_000).accepts();
    ok(999_999, 500_000).accepts();
    ok(1_000_001, 500_000).rejects();
    ok(0, 0).rejects();
    let mut t = remove_tx(1_000_000, 3_000_000, 500_000, 1);
    t.outputs[1].script = user();
    remove_params(Spend::new(REMOVE_B)).tx(t).rejects();
    let mut t = remove_tx(1_000_000, 3_000_000, 500_000, 1);
    t.inputs[3].asset = OTHER;
    remove_params(Spend::new(REMOVE_B)).tx(t).rejects();
    let mut t = remove_tx(1_000_000, 3_000_000, 500_000, 1);
    t.outputs[0].script = user();
    remove_params(Spend::new(REMOVE_B)).tx(t).accepts();
}

// ---------------------------------------------------------------- LP reserve

fn add_tx(d0: u64, d1: u64, m: u64, r0: u64, r1: u64) -> Tx {
    Tx {
        inputs: vec![
            inp(1, A0, r0, sa()), inp(2, A1, r1, sb()), inp(3, LP, LRES, slp()),
            inp(4, A0, d0, user()), inp(5, A1, d1, user()),
        ],
        outputs: vec![
            out(A0, r0 + d0, sa()), out(A1, r1 + d1, sb()), out(LP, LRES - m, slp()),
            out(LP, m, user()), Output::fee(1_000),
        ],
        index: 2,
        ..Default::default()
    }
}

fn lp_params<'a>(s: Spend<'a>) -> Spend<'a> {
    with_positions(s).param("LP_ASSET", &lit(LP)).param("PREMINT", &L.to_string())
}

#[test]
fn lp_add_bounds() {
    let go = |d1: u64, m: u64| lp_params(Spend::new(LP_ADD)).tx(add_tx(100_000, d1, m, 1_000_000, 4_000_000));
    go(400_000, 200_000).accepts();
    go(400_000, 199_999).accepts(); // floor-1 at integral ratio
    go(400_000, 200_001).rejects();
    go(399_999, 200_000).rejects(); // strict deposit upper bound
    go(400_001, 200_000).rejects();
    go(400_000, 0).rejects(); // l' < l strict
    // empty pool: 0 < 0 rejects
    lp_params(Spend::new(LP_ADD)).tx(add_tx(100, 100, 1, 0, 0)).rejects();
}

#[test]
fn lp_add_checks() {
    let base = || add_tx(100_000, 400_000, 200_000, 1_000_000, 4_000_000);
    let mut t = base(); t.outputs[2].asset = OTHER;
    lp_params(Spend::new(LP_ADD)).tx(t).rejects();
    let mut t = base(); t.outputs[2].script = user();
    lp_params(Spend::new(LP_ADD)).tx(t).rejects();
    // pool assets/scripts and depositor output are not checked here
    let mut t = base();
    t.outputs[0].asset = OTHER; t.outputs[0].script = user();
    t.outputs[1].asset = OTHER; t.outputs[3].amount = 0;
    lp_params(Spend::new(LP_ADD)).tx(t).accepts();
}

fn lpr_tx(l: u64, l2: u64, ua: [u8; 32], u: u64) -> Tx {
    Tx {
        inputs: vec![
            inp(1, A0, 10, sa()), inp(2, A1, 10, sb()), inp(3, LP, l, slp()), inp(4, ua, u, user()),
        ],
        outputs: vec![out(LP, l2, slp()), out(LP, l2, slp()), out(LP, l2, slp()), Output::fee(1_000)],
        index: 2,
        ..Default::default()
    }
}

#[test]
fn lp_remove_cases() {
    let go = |t: Tx| lp_params(Spend::new(LP_REMOVE)).tx(t);
    go(lpr_tx(1_000, 1_500, LP, 500)).accepts();
    go(lpr_tx(1_000, 1_500, LP, 10_000)).accepts(); // extra user LP allowed
    go(lpr_tx(1_000, 1_500, LP, 499)).rejects();
    go(lpr_tx(1_000, 1_000, LP, 500)).rejects(); // strict increase
    go(lpr_tx(1_000, 1_500, OTHER, 500)).rejects();
    let mut t = lpr_tx(1_000, 1_500, LP, 500); t.outputs[2].script = user();
    go(t).rejects();
    let mut t = lpr_tx(1_000, 1_500, LP, 500); t.outputs[2].asset = OTHER;
    go(t).rejects();
    // no premint cap
    go(lpr_tx(L, L + 5, LP, 5)).accepts();
}
