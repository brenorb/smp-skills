mod common;
use common::{Input, Output, Spend, Tx};

const L: u64 = 2_000_000_000_000_000;
const A0: u8 = 0x11;
const A1: u8 = 0x22;
const LP: u8 = 0x33;

fn lit(b: u8) -> String {
    format!("0x{}", hex::encode([b; 32]))
}
fn inp(asset: u8, amount: u64) -> Input {
    Input { asset: [asset; 32], amount, script: vec![0x51], ..Default::default() }
}
fn out(asset: u8, amount: u64) -> Output {
    Output { asset: [asset; 32], amount, script: vec![0x51] }
}
fn tx(index: usize, mut inputs: Vec<Input>, outputs: Vec<Output>) -> Tx {
    for (i, x) in inputs.iter_mut().enumerate() {
        x.txid = [i as u8 + 1; 32];
    }
    Tx { index, inputs, outputs, ..Default::default() }
}

// ---------- swaps ----------
fn swap_spend<'a>(src: &str) -> Spend<'a> {
    Spend::new(src)
        .param("ASSET0", &lit(A0))
        .param("ASSET1", &lit(A1))
        .param("INPUT_A", "0")
        .param("INPUT_B", "1")
        .param("OUTPUT_A", "0")
        .param("OUTPUT_B", "1")
        .param("FEE_N", "997")
        .param("FEE_D", "1000")
        .param("FEE_F", "3")
}
fn swap_a<'a>() -> Spend<'a> {
    swap_spend(include_str!("../simf/pool_a_swap.simf"))
}
fn swap_b<'a>() -> Spend<'a> {
    swap_spend(include_str!("../simf/pool_b_swap.simf"))
}
fn swap_tx(index: usize, r0: u64, r1: u64, n0: u64, n1: u64) -> Tx {
    tx(index, vec![inp(A0, r0), inp(A1, r1)], vec![out(A0, n0), out(A1, n1)])
}

#[test]
fn swap_a_boundary() {
    swap_a().tx(swap_tx(0, 1000, 1000, 1100, 910)).accepts();
    swap_a().tx(swap_tx(0, 1000, 1000, 1100, 909)).rejects();
    // no direction guard: reserve-B-side increase also passes when the invariant holds
    swap_a().tx(swap_tx(0, 1000, 1000, 910, 1100)).accepts();
    // unchanged reserves pass (fee makes invariant >=)
    swap_a().tx(swap_tx(0, 1000, 1000, 1000, 1000)).accepts();
}

#[test]
fn swap_b_boundary() {
    swap_b().tx(swap_tx(1, 1000, 1000, 910, 1100)).accepts();
    swap_b().tx(swap_tx(1, 1000, 1000, 909, 1100)).rejects();
    swap_b().tx(swap_tx(1, 1000, 1000, 1100, 910)).accepts();
}

#[test]
fn swap_checks_outputs() {
    let mut t = swap_tx(0, 1000, 1000, 1100, 910);
    t.outputs[0].asset = [9; 32];
    swap_a().tx(t).rejects();
    let mut t = swap_tx(0, 1000, 1000, 1100, 910);
    t.outputs[1].asset = [9; 32];
    swap_a().tx(t).rejects();
    let mut t = swap_tx(0, 1000, 1000, 1100, 910);
    t.outputs[0].script = vec![0x52];
    swap_a().tx(t).rejects();
    // A does not require output1's script
    let mut t = swap_tx(0, 1000, 1000, 1100, 910);
    t.outputs[1].script = vec![0x52];
    swap_a().tx(t).accepts();
    // B: output1 script must match, output0 script free
    let mut t = swap_tx(1, 1000, 1000, 910, 1100);
    t.outputs[1].script = vec![0x52];
    swap_b().tx(t).rejects();
    let mut t = swap_tx(1, 1000, 1000, 910, 1100);
    t.outputs[0].script = vec![0x52];
    swap_b().tx(t).accepts();
    let mut t = swap_tx(1, 1000, 1000, 910, 1100);
    t.outputs[0].asset = [9; 32];
    swap_b().tx(t).rejects();
    // missing output 1
    let mut t = swap_tx(0, 1000, 1000, 1100, 910);
    t.outputs.truncate(1);
    swap_a().tx(t).rejects();
    // missing sibling input
    let mut t = swap_tx(0, 1000, 1000, 1100, 910);
    t.inputs.truncate(1);
    swap_a().tx(t).rejects();
    // sibling input asset is not checked
    let mut t = swap_tx(0, 1000, 1000, 1100, 910);
    t.inputs[1].asset = [9; 32];
    swap_a().tx(t).accepts();
}

#[test]
fn swap_fee_helper_overflow() {
    // r0*F has nonzero high limb
    let big = 1u64 << 63;
    swap_a().tx(swap_tx(0, big, 1000, big, 1000)).rejects();
    // t3 = r0*D high limb nonzero (F=0 so t1 is fine)
    let s = swap_a().param("FEE_F", "0").param("FEE_N", "1000").param("FEE_D", "4");
    s.tx(swap_tx(0, big, 1000, 1, 1000)).rejects();
    // t2 = n0*N high limb
    let s = swap_a().param("FEE_F", "0").param("FEE_N", "4").param("FEE_D", "1");
    s.tx(swap_tx(0, 1, 1000, big, 1000)).rejects();
    // addition carry: 2^63*1 + 2^63*1
    let s = swap_a().param("FEE_F", "1").param("FEE_N", "1").param("FEE_D", "1");
    s.tx(swap_tx(0, big, 1, big, 1)).rejects();
    // same shape just below carry accepts
    let s = swap_a().param("FEE_F", "1").param("FEE_N", "1").param("FEE_D", "1");
    s.tx(swap_tx(0, big - 1, 1, big, 1)).accepts();
    // B mirror
    let s = swap_b().param("FEE_F", "1").param("FEE_N", "1").param("FEE_D", "1");
    s.tx(swap_tx(1, 1, big, 1, big)).rejects();
    swap_b().tx(swap_tx(1, 1000, big, 1000, big)).rejects();
}

#[test]
fn swap_zero_fee_params_are_not_validated() {
    // F, N, D unrelated: predicate does not check F=D-N
    let s = swap_a().param("FEE_F", "0").param("FEE_N", "0").param("FEE_D", "0");
    s.tx(swap_tx(0, 1000, 1000, 5, 5)).accepts();
}

// ---------- removals ----------
fn rem_spend<'a>(src: &str) -> Spend<'a> {
    Spend::new(src)
        .param("ASSET0", &lit(A0))
        .param("ASSET1", &lit(A1))
        .param("LP_ASSET", &lit(LP))
        .param("INPUT_A", "0")
        .param("INPUT_B", "1")
        .param("INPUT_LP", "2")
        .param("INPUT_USER_LP", "3")
        .param("OUTPUT_A", "0")
        .param("OUTPUT_B", "1")
        .param("OUTPUT_LP", "2")
}
fn rem_a<'a>() -> Spend<'a> {
    rem_spend(include_str!("../simf/pool_a_remove.simf"))
}
fn rem_b<'a>() -> Spend<'a> {
    rem_spend(include_str!("../simf/pool_b_remove.simf"))
}
// s = L - l = 1000
const LRES: u64 = L - 1000;
fn rem_tx(index: usize, r0: u64, r1: u64, n0: u64, n1: u64, b: u64) -> Tx {
    tx(
        index,
        vec![inp(A0, r0), inp(A1, r1), inp(LP, LRES), inp(LP, 500)],
        vec![out(A0, n0), out(A1, n1), out(LP, LRES.wrapping_add(b))],
    )
}

#[test]
fn remove_a_bounds() {
    // p0 = 100, s = 1000 => b in [100, 101]
    rem_a().tx(rem_tx(0, 1000, 1000, 900, 1000, 100)).accepts();
    rem_a().tx(rem_tx(0, 1000, 1000, 900, 1000, 101)).accepts();
    rem_a().tx(rem_tx(0, 1000, 1000, 900, 1000, 99)).rejects();
    rem_a().tx(rem_tx(0, 1000, 1000, 900, 1000, 102)).rejects();
    // non-integral ratio: r0=1001, p0=100: b*1001 in [100000, 101000] => b=100 ok, 101 (101101) no
    rem_a().tx(rem_tx(0, 1001, 1000, 901, 1000, 100)).accepts();
    rem_a().tx(rem_tx(0, 1001, 1000, 901, 1000, 101)).rejects();
    // sibling reserve imposes no constraint
    rem_a().tx(rem_tx(0, 1000, 5, 900, 7777, 100)).accepts();
}

#[test]
fn remove_a_requirements() {
    // n0 must be strictly below r0
    rem_a().tx(rem_tx(0, 1000, 1000, 1000, 1000, 0)).rejects();
    rem_a().tx(rem_tx(0, 1000, 1000, 1001, 1000, 0)).rejects();
    let mut t = rem_tx(0, 1000, 1000, 900, 1000, 100);
    t.outputs[0].asset = [9; 32];
    rem_a().tx(t).rejects();
    let mut t = rem_tx(0, 1000, 1000, 900, 1000, 100);
    t.outputs[1].asset = [9; 32];
    rem_a().tx(t).rejects();
    let mut t = rem_tx(0, 1000, 1000, 900, 1000, 100);
    t.outputs[0].script = vec![0x52];
    rem_a().tx(t).rejects();
    // input3 must carry LP asset; amount not inspected
    let mut t = rem_tx(0, 1000, 1000, 900, 1000, 100);
    t.inputs[3].asset = [9; 32];
    rem_a().tx(t).rejects();
    let mut t = rem_tx(0, 1000, 1000, 900, 1000, 100);
    t.inputs[3].amount = 0;
    rem_a().tx(t).accepts();
    // no input3
    let mut t = rem_tx(0, 1000, 1000, 900, 1000, 100);
    t.inputs.truncate(3);
    rem_a().tx(t).rejects();
    // LP reserve asset/script/increase unchecked: output2 differs
    let mut t = rem_tx(0, 1000, 1000, 900, 1000, 100);
    t.outputs[2].asset = [9; 32];
    t.outputs[2].script = vec![0x99];
    rem_a().tx(t).accepts();
    // output1 script is free
    let mut t = rem_tx(0, 1000, 1000, 900, 1000, 100);
    t.outputs[1].script = vec![0x99];
    rem_a().tx(t).accepts();
}

#[test]
fn remove_b_bounds_and_requirements() {
    rem_b().tx(rem_tx(1, 1000, 1000, 1000, 900, 100)).accepts();
    rem_b().tx(rem_tx(1, 1000, 1000, 1000, 900, 101)).accepts();
    rem_b().tx(rem_tx(1, 1000, 1000, 1000, 900, 99)).rejects();
    rem_b().tx(rem_tx(1, 1000, 1000, 1000, 900, 102)).rejects();
    rem_b().tx(rem_tx(1, 1000, 1001, 1000, 901, 100)).accepts();
    rem_b().tx(rem_tx(1, 1000, 1001, 1000, 901, 101)).rejects();
    rem_b().tx(rem_tx(1, 1000, 1000, 1000, 1000, 0)).rejects();
    let mut t = rem_tx(1, 1000, 1000, 1000, 900, 100);
    t.outputs[1].script = vec![0x52];
    rem_b().tx(t).rejects();
    // output0 script is free for B
    let mut t = rem_tx(1, 1000, 1000, 1000, 900, 100);
    t.outputs[0].script = vec![0x52];
    rem_b().tx(t).accepts();
    let mut t = rem_tx(1, 1000, 1000, 1000, 900, 100);
    t.outputs[0].asset = [9; 32];
    rem_b().tx(t).rejects();
    let mut t = rem_tx(1, 1000, 1000, 1000, 900, 100);
    t.inputs[3].asset = [9; 32];
    rem_b().tx(t).rejects();
}

#[test]
fn remove_wrapping_supply() {
    // l = 0 => s = L; b wraps if l' < l
    let mk = |l2: u64| {
        tx(
            0,
            vec![inp(A0, 1000), inp(A1, 1000), inp(LP, 0), inp(LP, 1)],
            vec![out(A0, 999), out(A1, 1000), out(LP, l2)],
        )
    };
    // p0=1, s=L: b*1000 in [L, 2L] => b in [2e12, 4e12]
    rem_a().tx(mk(2_000_000_000_000)).accepts();
    rem_a().tx(mk(1_999_999_999_999)).rejects();
}

// ---------- LP reserve ----------
fn lp_spend<'a>(src: &str) -> Spend<'a> {
    Spend::new(src)
        .param("LP_ASSET", &lit(LP))
        .param("INPUT_A", "0")
        .param("INPUT_B", "1")
        .param("INPUT_USER_LP", "3")
        .param("OUTPUT_A", "0")
        .param("OUTPUT_B", "1")
        .param("OUTPUT_LP", "2")
}
fn lp_add<'a>() -> Spend<'a> {
    lp_spend(include_str!("../simf/lp_add.simf"))
}
fn lp_remove<'a>() -> Spend<'a> {
    lp_spend(include_str!("../simf/lp_remove.simf"))
}
// s = 1_000_000
const LADD: u64 = L - 1_000_000;
fn add_tx(n0: u64, n1: u64, m: u64) -> Tx {
    tx(
        2,
        vec![inp(A0, 1000), inp(A1, 2000), inp(LP, LADD)],
        vec![out(A0, n0), out(A1, n1), out(LP, LADD - m)],
    )
}

#[test]
fn lp_add_bounds() {
    // d0=100 d1=200: m in {99999, 100000}
    lp_add().tx(add_tx(1100, 2200, 100_000)).accepts();
    lp_add().tx(add_tx(1100, 2200, 99_999)).accepts();
    lp_add().tx(add_tx(1100, 2200, 99_998)).rejects();
    lp_add().tx(add_tx(1100, 2200, 100_001)).rejects();
    // d1 ratio: lower bound inclusive, upper bound strict
    lp_add().tx(add_tx(1100, 2201, 100_000)).rejects();
    lp_add().tx(add_tx(1100, 2199, 100_000)).rejects();
    // d1 = floor(d0*r1/r0) with non-integral ratio: r0=1000,r1=2001,d0=100 => 200.1 -> 200
    let t = tx(
        2,
        vec![inp(A0, 1000), inp(A1, 2001), inp(LP, LADD)],
        vec![out(A0, 1100), out(A1, 2201), out(LP, LADD - 100_000)],
    );
    lp_add().tx(t).accepts();
    let t = tx(
        2,
        vec![inp(A0, 1000), inp(A1, 2001), inp(LP, LADD)],
        vec![out(A0, 1100), out(A1, 2202), out(LP, LADD - 100_000)],
    );
    lp_add().tx(t).rejects();
}

#[test]
fn lp_add_requirements() {
    // l' must be < l
    lp_add().tx(add_tx(1100, 2200, 0)).rejects();
    let mut t = add_tx(1100, 2200, 100_000);
    t.outputs[2].amount = LADD + 1;
    lp_add().tx(t).rejects();
    let mut t = add_tx(1100, 2200, 100_000);
    t.outputs[2].asset = [9; 32];
    lp_add().tx(t).rejects();
    let mut t = add_tx(1100, 2200, 100_000);
    t.outputs[2].script = vec![0x52];
    lp_add().tx(t).rejects();
    // pool assets/scripts and depositor output unchecked
    let mut t = add_tx(1100, 2200, 100_000);
    t.outputs[0].asset = [9; 32];
    t.outputs[1].script = vec![0x77];
    t.inputs[0].asset = [8; 32];
    lp_add().tx(t).accepts();
    // empty pool: both reserves zero => strict upper bound 0<0 rejects
    let t = tx(
        2,
        vec![inp(A0, 0), inp(A1, 0), inp(LP, LADD)],
        vec![out(A0, 10), out(A1, 10), out(LP, LADD - 1)],
    );
    lp_add().tx(t).rejects();
    // missing output0
    let mut t = add_tx(1100, 2200, 100_000);
    t.outputs.remove(0);
    lp_add().tx(t).rejects();
}

#[test]
fn lp_add_wrapping_decrease() {
    // n0 < r0 wraps d0 to a huge number; d0*s then fails the m bound
    lp_add().tx(add_tx(900, 1800, 100_000)).rejects();
}

fn rm_tx(l: u64, l2: u64, u: u64) -> Tx {
    tx(
        2,
        vec![inp(A0, 1000), inp(A1, 1000), inp(LP, l), inp(LP, u)],
        vec![out(A0, 1), out(A1, 1), out(LP, l2)],
    )
}

#[test]
fn lp_remove_bounds() {
    lp_remove().tx(rm_tx(1000, 1500, 500)).accepts();
    lp_remove().tx(rm_tx(1000, 1500, 501)).accepts();
    lp_remove().tx(rm_tx(1000, 1500, 499)).rejects();
    lp_remove().tx(rm_tx(1000, 1000, 500)).rejects();
    lp_remove().tx(rm_tx(1000, 999, 500)).rejects();
    // no premint cap
    lp_remove().tx(rm_tx(1000, L + 5, u64::MAX)).accepts();
}

#[test]
fn lp_remove_requirements() {
    let mut t = rm_tx(1000, 1500, 500);
    t.outputs[2].asset = [9; 32];
    lp_remove().tx(t).rejects();
    let mut t = rm_tx(1000, 1500, 500);
    t.outputs[2].script = vec![0x52];
    lp_remove().tx(t).rejects();
    let mut t = rm_tx(1000, 1500, 500);
    t.inputs[3].asset = [9; 32];
    lp_remove().tx(t).rejects();
    let mut t = rm_tx(1000, 1500, 500);
    t.inputs.truncate(3);
    lp_remove().tx(t).rejects();
    // pool outputs unchecked
    let mut t = rm_tx(1000, 1500, 500);
    t.outputs.truncate(3);
    t.outputs[0].asset = [9; 32];
    lp_remove().tx(t).accepts();
}

// ---------- creation ----------
fn create<'a>() -> Spend<'a> {
    Spend::new(include_str!("../simf/contract.simf"))
        .param("ASSET0", &lit(A0))
        .param("ASSET1", &lit(A1))
        .witness("M", "2000000")
}
fn create_tx(d0: u64, d1: u64, issued: Option<u64>, lp_left: u64) -> Tx {
    let mut i0 = inp(A0, 5);
    i0.issuance = issued;
    tx(
        0,
        vec![i0],
        vec![out(A0, d0), out(A1, d1), out(0x44, lp_left), out(0x44, 7)],
    )
}

#[test]
fn creation_sqrt_bounds() {
    let t = create_tx(1_000_000, 4_000_000, Some(L), L - 2_000_000);
    create().tx(t.clone()).accepts();
    create().witness("M", "1999999").tx(create_tx(1_000_000, 4_000_000, Some(L), L - 1_999_999)).rejects();
    create().witness("M", "2000001").tx(create_tx(1_000_000, 4_000_000, Some(L), L - 2_000_001)).rejects();
    // non-perfect square: floor only
    create().witness("M", "2").tx(create_tx(2, 3, Some(L), L - 2)).accepts();
    create().witness("M", "3").tx(create_tx(2, 3, Some(L), L - 3)).rejects();
    create().witness("M", "1").tx(create_tx(2, 3, Some(L), L - 1)).rejects();
    // zero deposits, zero m accepted (no positivity checks)
    create().witness("M", "0").tx(create_tx(0, 0, Some(L), L)).accepts();
    // full 128-bit product: 2^40 * 2^40
    let p = 1u64 << 40;
    create().witness("M", &p.to_string()).tx(create_tx(p, p, Some(L), L - p)).accepts();
}

#[test]
fn creation_requirements() {
    let ok = || create_tx(1_000_000, 4_000_000, Some(L), L - 2_000_000);
    create().tx(ok()).accepts();
    create().tx(create_tx(1_000_000, 4_000_000, Some(L - 1), L - 2_000_000)).rejects();
    create().tx(create_tx(1_000_000, 4_000_000, Some(L + 1), L - 2_000_000)).rejects();
    create().tx(create_tx(1_000_000, 4_000_000, None, L - 2_000_000)).rejects();
    create().tx(create_tx(1_000_000, 4_000_000, Some(L), L - 2_000_001)).rejects();
    let mut t = ok();
    t.outputs[0].asset = [9; 32];
    create().tx(t).rejects();
    let mut t = ok();
    t.outputs[1].asset = [9; 32];
    create().tx(t).rejects();
    // output2 asset, scripts, output3 unchecked
    let mut t = ok();
    t.outputs[2].asset = [1; 32];
    t.outputs[0].script = vec![0x99];
    t.outputs.truncate(3);
    create().tx(t).accepts();
    // missing output2
    let mut t = ok();
    t.outputs.truncate(2);
    create().tx(t).rejects();
    // output2 amount wraps: m > L gives (L-m) mod 2^64
    let m = L + 5;
    create().witness("M", &m.to_string()).tx(create_tx(1, 1, Some(L), L.wrapping_sub(m))).rejects();
}
