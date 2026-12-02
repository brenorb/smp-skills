mod common;
use common::{Input, Output, Spend, Tx};

const CREATE: &str = include_str!("../simf/contract.simf");
const SWAP_A: &str = include_str!("../simf/swap_a.simf");
const SWAP_B: &str = include_str!("../simf/swap_b.simf");
const REM_A: &str = include_str!("../simf/remove_a.simf");
const REM_B: &str = include_str!("../simf/remove_b.simf");
const LP_ADD: &str = include_str!("../simf/lp_add.simf");
const LP_REM: &str = include_str!("../simf/lp_remove.simf");
const LIB_MATH: &str = "use crate::lib::math::{fee_check, wsub, winc}; ";

const A: [u8; 32] = [0xa0; 32];
const B: [u8; 32] = [0xb0; 32];
const LP: [u8; 32] = [0xc0; 32];
const OTHER: [u8; 32] = [0xd0; 32];
const PREMINT_REAL: u64 = 2_000_000_000_000_000;
const PREMINT: u64 = 1_000_000;

fn h(a: [u8; 32]) -> String { format!("0x{}", hex::encode(a)) }
fn script() -> Vec<u8> { vec![0x51, 0x01] }
fn other_script() -> Vec<u8> { vec![0x52, 0x02] }

fn inp(asset: [u8; 32], amount: u64) -> Input {
    Input { asset, amount, script: script(), ..Default::default() }
}
fn out(asset: [u8; 32], amount: u64) -> Output { Output { asset, amount, script: script() } }
fn out_s(asset: [u8; 32], amount: u64, s: Vec<u8>) -> Output { Output { asset, amount, script: s } }

fn positions(s: Spend<'static>) -> Spend<'static> { s }

fn with_assets(s: Spend<'static>) -> Spend<'static> {
    s.param("ASSET0", &h(A)).param("ASSET1", &h(B))
}
fn with_out_pos(s: Spend<'static>) -> Spend<'static> {
    s.param("OUT_A", "0").param("OUT_B", "1")
}
fn with_fee(s: Spend<'static>) -> Spend<'static> {
    s.param("FEE_NUM", "997").param("FEE_DEN", "1000").param("FEE_DIFF", "3")
}

// ---------- swaps ----------
fn swap_a(n0: u64, n1: u64) -> Spend<'static> {
    let s = with_fee(with_out_pos(with_assets(Spend::new(SWAP_A))))
        .param("IN_B", "1");
    let tx = Tx {
        inputs: vec![inp(A, 1000), inp(B, 1000)],
        outputs: vec![out(A, n0), out(B, n1)],
        index: 0,
        ..Default::default()
    };
    s.tx(tx.clone()).signed_tx(tx)
}
fn swap_b(n0: u64, n1: u64) -> Spend<'static> {
    let s = with_fee(with_out_pos(with_assets(Spend::new(SWAP_B))))
        .param("IN_A", "0");
    let tx = Tx {
        inputs: vec![inp(A, 1000), inp(B, 1000)],
        outputs: vec![out(A, n0), out(B, n1)],
        index: 1,
        ..Default::default()
    };
    s.tx(tx.clone()).signed_tx(tx)
}

#[test]
fn swap_a_boundary() {
    swap_a(1100, 910).accepts();
    swap_a(1100, 909).rejects();
    swap_a(1000, 1000).accepts(); // no-op passes: (r*F+r*N)*r >= r*D*r
    swap_a(1100, 5000).accepts(); // no direction guard
    // reverse direction: A reserve shrinks, B grows
    swap_a(910, 1100).accepts();
    swap_a(909, 1100).accepts();
    swap_a(908, 1100).rejects();
}

#[test]
fn swap_a_requirements() {
    // wrong output assets
    let tx = |o: Vec<Output>| Tx { inputs: vec![inp(A, 1000), inp(B, 1000)], outputs: o, index: 0, ..Default::default() };
    let base = || with_fee(with_out_pos(with_assets(Spend::new(SWAP_A)))).param("IN_B", "1");
    base().tx(tx(vec![out(OTHER, 1100), out(B, 910)])).rejects();
    base().tx(tx(vec![out(A, 1100), out(OTHER, 910)])).rejects();
    // output0 script must be current
    base().tx(tx(vec![out_s(A, 1100, other_script()), out(B, 910)])).rejects();
    // output1 script is unconstrained
    base().tx(tx(vec![out(A, 1100), out_s(B, 910, other_script())])).accepts();
    // missing output1
    base().tx(tx(vec![out(A, 1100)])).rejects();
    // sibling B input missing
    base().tx(Tx { inputs: vec![inp(A, 1000)], outputs: vec![out(A, 1100), out(B, 910)], index: 0, ..Default::default() }).rejects();
    // sibling input asset is not checked
    base().tx(Tx { inputs: vec![inp(A, 1000), inp(OTHER, 1000)], outputs: vec![out(A, 1100), out(B, 910)], index: 0, ..Default::default() }).accepts();
}

#[test]
fn swap_a_overflow_rejections() {
    // r0*F has a nonzero high limb: r0 = 2^63, F = 3
    let big = 1u64 << 63;
    let tx = Tx { inputs: vec![inp(A, big), inp(B, 1000)], outputs: vec![out(A, big), out(B, 1000)], index: 0, ..Default::default() };
    with_fee(with_out_pos(with_assets(Spend::new(SWAP_A)))).param("IN_B", "1").tx(tx).rejects();
    // n0*N overflow
    let tx = Tx { inputs: vec![inp(A, 1000), inp(B, 1000)], outputs: vec![out(A, u64::MAX), out(B, 1000)], index: 0, ..Default::default() };
    with_fee(with_out_pos(with_assets(Spend::new(SWAP_A)))).param("IN_B", "1").tx(tx).rejects();
}

#[test]
fn swap_b_boundary() {
    swap_b(910, 1100).accepts();
    swap_b(909, 1100).rejects();
    swap_b(1000, 1000).accepts();
    swap_b(5000, 1100).accepts();
}

#[test]
fn swap_b_requirements() {
    let tx = |o: Vec<Output>| Tx { inputs: vec![inp(A, 1000), inp(B, 1000)], outputs: o, index: 1, ..Default::default() };
    let base = || with_fee(with_out_pos(with_assets(Spend::new(SWAP_B)))).param("IN_A", "0");
    base().tx(tx(vec![out(A, 910), out(B, 1100)])).accepts();
    base().tx(tx(vec![out(OTHER, 910), out(B, 1100)])).rejects();
    base().tx(tx(vec![out(A, 910), out(OTHER, 1100)])).rejects();
    // output1 must be current script, output0 unconstrained
    base().tx(tx(vec![out(A, 910), out_s(B, 1100, other_script())])).rejects();
    base().tx(tx(vec![out_s(A, 910, other_script()), out(B, 1100)])).accepts();
    // overflow in r1*F
    let big = 1u64 << 63;
    base().tx(Tx { inputs: vec![inp(A, 1000), inp(B, big)], outputs: vec![out(A, 1000), out(B, big)], index: 1, ..Default::default() }).rejects();
}

#[test]
fn fee_helper_edges() {
    // sum carry: t1 + t2 overflows u64 without high limbs: r*F = 2^63 (r=2^62,F=2), n*N = 2^63 (n=2^62,N=2)
    let src = format!("{} fn main() {{ fee_check(4611686018427387904, 4611686018427387904, 1, 1, 2, 4, 2); }}", LIB_MATH);
    Spend::new(Box::leak(src.into_boxed_str())).rejects();
    // no carry, low products fine: (2*3+3*2)*1 = 12 >= (2*5)*1 = 10
    let src = format!("{} fn main() {{ fee_check(2, 3, 1, 1, 2, 5, 3); }}", LIB_MATH);
    Spend::new(Box::leak(src.into_boxed_str())).accepts();
    // exact equality passes: (1*3+1*2)*1=5 >= 1*5*1
    let src = format!("{} fn main() {{ fee_check(1, 1, 1, 1, 2, 5, 3); }}", LIB_MATH);
    Spend::new(Box::leak(src.into_boxed_str())).accepts();
    // 128-bit comparison: products exceed 64 bits on the final step
    let src = format!("{} fn main() {{ fee_check(4294967296, 1, 4294967296, 4294967297, 1, 1, 1); }}", LIB_MATH);
    Spend::new(Box::leak(src.into_boxed_str())).accepts();
    // wrapping helpers
    let src = format!("{} fn main() {{ assert!(jet::eq_64(wsub(0, 1), 18446744073709551615)); assert!(jet::eq_64(winc(18446744073709551615), 0)); }}", LIB_MATH);
    Spend::new(Box::leak(src.into_boxed_str())).accepts();
}

// ---------- removals ----------
// L = 1_000_000, l = 900_000 -> s = 100_000. Burn b = 10_000 => p = floor(b*r/s) = r/10.
fn rem_common(s: Spend<'static>) -> Spend<'static> {
    with_out_pos(with_assets(s))
        .param("IN_A", "0").param("IN_B", "1").param("IN_LP", "2").param("IN_USER_LP", "3")
        .param("OUT_LP", "2").param("LP_ASSET", &h(LP)).param("PREMINT", &PREMINT.to_string())
}
fn rem_tx(index: usize, n0: u64, n1: u64, lp_out: u64, user_asset: [u8; 32], user_amt: u64) -> Tx {
    Tx {
        inputs: vec![inp(A, 1000), inp(B, 1000), inp(LP, 900_000), inp(user_asset, user_amt)],
        outputs: vec![out(A, n0), out(B, n1), out(LP, lp_out)],
        index,
        ..Default::default()
    }
}
fn rem_a(n0: u64, lp_out: u64) -> Spend<'static> {
    rem_common(Spend::new(REM_A)).tx(rem_tx(0, n0, 1000, lp_out, LP, 10_000))
}
fn rem_b(n1: u64, lp_out: u64) -> Spend<'static> {
    rem_common(Spend::new(REM_B)).tx(rem_tx(1, 1000, n1, lp_out, LP, 10_000))
}

#[test]
fn remove_a_boundaries() {
    rem_a(900, 910_000).accepts(); // p = 100 = floor
    rem_a(901, 910_000).accepts(); // p = 99 = floor-1 (integral ratio)
    rem_a(902, 910_000).rejects(); // p = 98
    rem_a(899, 910_000).rejects(); // p = 101 (ceil above integral)
    rem_a(1000, 910_000).rejects(); // n0 < r0 strict
    rem_a(1001, 910_000).rejects();
    rem_a(900, 900_000).rejects(); // b=0: p*s=1e7 > 0
    // non-integral ratio: b=10_001 -> b*r/s = 100.01 -> floor 100 ok, 101 (ceil) rejected
    rem_a(900, 910_001).accepts();
    rem_a(899, 910_001).rejects();
    // wrapping b when LP reserve shrinks: b = l'-l mod 2^64 is huge -> rejects
    rem_a(900, 800_000).rejects();
}

#[test]
fn remove_a_requirements() {
    let base = || rem_common(Spend::new(REM_A));
    // output asset checks
    base().tx(Tx { outputs: vec![out(OTHER, 900), out(B, 1000), out(LP, 910_000)], ..rem_tx(0, 900, 1000, 910_000, LP, 10_000) }).rejects();
    base().tx(Tx { outputs: vec![out(A, 900), out(OTHER, 1000), out(LP, 910_000)], ..rem_tx(0, 900, 1000, 910_000, LP, 10_000) }).rejects();
    // output0 script
    base().tx(Tx { outputs: vec![out_s(A, 900, other_script()), out(B, 1000), out(LP, 910_000)], ..rem_tx(0, 900, 1000, 910_000, LP, 10_000) }).rejects();
    // input3 asset must be LP; amount not inspected
    base().tx(rem_tx(0, 900, 1000, 910_000, OTHER, 10_000)).rejects();
    base().tx(rem_tx(0, 900, 1000, 910_000, LP, 0)).accepts();
    // output1/2 script and output2 asset are not checked; sibling reserve amount not constrained
    base().tx(Tx { outputs: vec![out(A, 900), out(B, 1000), out_s(OTHER, 910_000, other_script())], ..rem_tx(0, 900, 1000, 910_000, LP, 10_000) }).accepts();
    base().tx(Tx { outputs: vec![out(A, 900), out_s(B, 1, other_script()), out(LP, 910_000)], ..rem_tx(0, 900, 1000, 910_000, LP, 10_000) }).accepts();
    // missing LP reserve output rejects
    base().tx(Tx { outputs: vec![out(A, 900), out(B, 1000)], ..rem_tx(0, 900, 1000, 910_000, LP, 10_000) }).rejects();
    // missing user LP input rejects
    base().tx(Tx { inputs: vec![inp(A, 1000), inp(B, 1000), inp(LP, 900_000)], ..rem_tx(0, 900, 1000, 910_000, LP, 10_000) }).rejects();
}

#[test]
fn remove_a_real_premint_edge() {
    // L-l wraps when l > L: s = (L-l) mod 2^64 (huge); b=0 -> p*s <= 0 requires p=0 -> n0==r0 rejected by n0<r0
    let s = with_out_pos(with_assets(Spend::new(REM_A)))
        .param("IN_A", "0").param("IN_B", "1").param("IN_LP", "2").param("IN_USER_LP", "3")
        .param("OUT_LP", "2").param("LP_ASSET", &h(LP)).param("PREMINT", &PREMINT_REAL.to_string());
    let tx = Tx {
        inputs: vec![inp(A, 1000), inp(B, 1000), inp(LP, PREMINT_REAL - 1_000_000), inp(LP, 1)],
        outputs: vec![out(A, 990), out(B, 1000), out(LP, PREMINT_REAL - 1_000_000 + 10_000)],
        index: 0,
        ..Default::default()
    };
    s.tx(tx).accepts();
}

#[test]
fn remove_b_boundaries() {
    rem_b(900, 910_000).accepts();
    rem_b(901, 910_000).accepts();
    rem_b(902, 910_000).rejects();
    rem_b(899, 910_000).rejects();
    rem_b(1000, 910_000).rejects();
}

#[test]
fn remove_b_requirements() {
    let base = || rem_common(Spend::new(REM_B));
    base().tx(Tx { outputs: vec![out(A, 1000), out_s(B, 900, other_script()), out(LP, 910_000)], ..rem_tx(1, 1000, 900, 910_000, LP, 10_000) }).rejects();
    // output0 script unconstrained
    base().tx(Tx { outputs: vec![out_s(A, 1000, other_script()), out(B, 900), out(LP, 910_000)], ..rem_tx(1, 1000, 900, 910_000, LP, 10_000) }).accepts();
    base().tx(Tx { outputs: vec![out(OTHER, 1000), out(B, 900), out(LP, 910_000)], ..rem_tx(1, 1000, 900, 910_000, LP, 10_000) }).rejects();
    base().tx(Tx { outputs: vec![out(A, 1000), out(OTHER, 900), out(LP, 910_000)], ..rem_tx(1, 1000, 900, 910_000, LP, 10_000) }).rejects();
    base().tx(rem_tx(1, 1000, 900, 910_000, OTHER, 10_000)).rejects();
    base().tx(rem_tx(1, 1000, 900, 910_000, LP, 0)).accepts();
}

// ---------- LP reserve add ----------
// L=1_000_000, l=900_000 (s=100_000), r0=1000, r1=2000.
fn add_spend(n0: u64, n1: u64, lp_out: u64) -> Spend<'static> {
    add_with(vec![out(A, n0), out(B, n1), out(LP, lp_out)])
}
fn add_with(outputs: Vec<Output>) -> Spend<'static> {
    Spend::new(LP_ADD)
        .param("IN_A", "0").param("IN_B", "1").param("OUT_A", "0").param("OUT_B", "1").param("OUT_LP", "2")
        .param("LP_ASSET", &h(LP)).param("PREMINT", &PREMINT.to_string())
        .tx(Tx {
            inputs: vec![inp(A, 1000), inp(B, 2000), inp(LP, 900_000)],
            outputs,
            index: 2,
            ..Default::default()
        })
}

#[test]
fn lp_add_boundaries() {
    // d0=100, d1=200, m=10000
    add_spend(1100, 2200, 890_000).accepts();
    add_spend(1100, 2200, 890_001).accepts() ; // m=9999 = floor-1 (integral)
    add_spend(1100, 2200, 889_999).rejects(); // m=10001 > ceil bound
    add_spend(1100, 2200, 880_000).rejects(); // m=20000
    // deposit ratio: d1 strictly below (d1+1)*r0/... : d1=200 ok, 199 reject, 201 reject
    add_spend(1100, 2199, 890_000).rejects();
    add_spend(1100, 2201, 890_000).rejects();
    // l' < l strict
    add_spend(1100, 2200, 900_000).rejects();
    add_spend(1100, 2200, 900_001).rejects();
}

#[test]
fn lp_add_nonintegral_floor() {
    // d0=150: d1 = floor(150*2000/1000)=300; m: 100*..; s=100000: d0*s=15e6, /r0 = 15000
    add_spend(1150, 2300, 885_000).accepts();
    // d0=7 -> d1 = 14, d0*s/r0 = 700 ; non-integral case: d0=1 -> d1=2 ; d0*s=100000/1000=100 integral
    // r0=1000, d0=3 -> d0*s=300000 -> m=300 integral. Use a nonintegral ratio via different premint test below.
    add_spend(1003, 2006, 899_700).accepts();
}

#[test]
fn lp_add_nonintegral_ratio() {
    // l=899_999 -> s=100_001 ; d0=3 -> d0*s=300_003 ; /1000 = 300.003 -> floor 300 ok, 301 (ceil) rejected
    let mk = |lp_out: u64| {
        Spend::new(LP_ADD)
            .param("IN_A", "0").param("IN_B", "1").param("OUT_A", "0").param("OUT_B", "1").param("OUT_LP", "2")
            .param("LP_ASSET", &h(LP)).param("PREMINT", &PREMINT.to_string())
            .tx(Tx {
                inputs: vec![inp(A, 1000), inp(B, 2000), inp(LP, 899_999)],
                outputs: vec![out(A, 1003), out(B, 2006), out(LP, lp_out)],
                index: 2,
                ..Default::default()
            })
    };
    mk(899_999 - 300).accepts();
    mk(899_999 - 299).rejects(); // m=299: (m+1)*r0 = 300_000 < 300_003
    mk(899_999 - 301).rejects(); // ceil
}

#[test]
fn lp_add_requirements() {
    add_with(vec![out(OTHER, 1100), out(B, 2200), out(LP, 890_000)]).accepts(); // pool assets not checked
    add_with(vec![out(A, 1100), out(B, 2200), out(OTHER, 890_000)]).rejects(); // LP asset checked
    add_with(vec![out(A, 1100), out(B, 2200), out_s(LP, 890_000, other_script())]).rejects(); // script checked
    add_with(vec![out_s(A, 1100, other_script()), out_s(B, 2200, other_script()), out(LP, 890_000)]).accepts();
    add_with(vec![out(A, 1100), out(B, 2200)]).rejects(); // missing output2
    // zero reserves: strict deposit bound 0 < 0 rejects
    let z = Spend::new(LP_ADD)
        .param("IN_A", "0").param("IN_B", "1").param("OUT_A", "0").param("OUT_B", "1").param("OUT_LP", "2")
        .param("LP_ASSET", &h(LP)).param("PREMINT", &PREMINT.to_string())
        .tx(Tx {
            inputs: vec![inp(A, 0), inp(B, 0), inp(LP, 900_000)],
            outputs: vec![out(A, 100), out(B, 100), out(LP, 890_000)],
            index: 2,
            ..Default::default()
        });
    z.rejects();
}

// ---------- LP reserve remove ----------
fn lp_rem(lp_out: u64, user_asset: [u8; 32], user_amt: u64) -> Spend<'static> {
    Spend::new(LP_REM)
        .param("IN_USER_LP", "3").param("OUT_LP", "2").param("LP_ASSET", &h(LP))
        .tx(Tx {
            inputs: vec![inp(A, 1000), inp(B, 1000), inp(LP, 900_000), inp(user_asset, user_amt)],
            outputs: vec![out(A, 1), out(B, 1), out(LP, lp_out)],
            index: 2,
            ..Default::default()
        })
}

#[test]
fn lp_remove_cases() {
    lp_rem(910_000, LP, 10_000).accepts(); // b == u
    lp_rem(910_000, LP, 20_000).accepts();
    lp_rem(910_000, LP, 9_999).rejects();
    lp_rem(900_000, LP, 10_000).rejects(); // strict increase
    lp_rem(899_999, LP, 10_000).rejects();
    lp_rem(910_000, OTHER, 10_000).rejects(); // input3 asset
    lp_rem(910_001, LP, 10_000).rejects();
    // output2 asset / script
    let base = |o: Vec<Output>| Spend::new(LP_REM)
        .param("IN_USER_LP", "3").param("OUT_LP", "2").param("LP_ASSET", &h(LP))
        .tx(Tx { inputs: vec![inp(A, 1), inp(B, 1), inp(LP, 900_000), inp(LP, 10_000)], outputs: o, index: 2, ..Default::default() });
    base(vec![out(A, 1), out(B, 1), out(OTHER, 910_000)]).rejects();
    base(vec![out(A, 1), out(B, 1), out_s(LP, 910_000, other_script())]).rejects();
    base(vec![out(A, 1), out(B, 1)]).rejects();
    // no pool outputs needed; user input missing rejects
    base(vec![out(LP, 910_000)]).rejects(); // output2 missing since only index 0
    Spend::new(LP_REM)
        .param("IN_USER_LP", "3").param("OUT_LP", "2").param("LP_ASSET", &h(LP))
        .tx(Tx { inputs: vec![inp(A, 1), inp(B, 1), inp(LP, 900_000)], outputs: vec![out(A, 1), out(B, 1), out(LP, 910_000)], index: 2, ..Default::default() })
        .rejects();
}

// ---------- creation ----------
fn create(d0: u64, d1: u64, m: u64, issue: u64, out2: u64) -> Spend<'static> {
    create_with(m, issue, vec![out(A, d0), out(B, d1), out(OTHER, out2)])
}
fn create_with(m: u64, issue: u64, outputs: Vec<Output>) -> Spend<'static> {
    Spend::new(CREATE)
        .param("ASSET0", &h(A)).param("ASSET1", &h(B))
        .param("OUT_A", "0").param("OUT_B", "1").param("OUT_LP", "2")
        .param("PREMINT", &PREMINT_REAL.to_string())
        .witness("INITIAL_LP", &m.to_string())
        .tx(Tx {
            inputs: vec![Input { issuance: Some(issue), ..inp(OTHER, 5000) }],
            outputs,
            index: 0,
            ..Default::default()
        })
}

#[test]
fn creation_sqrt_bounds() {
    let l = PREMINT_REAL;
    create(1000, 4000, 2000, l, l - 2000).accepts();
    create(1000, 4000, 1999, l, l - 1999).rejects(); // floor-1 excluded by strict upper
    create(1000, 4000, 2001, l, l - 2001).rejects();
    create(1000, 4001, 2000, l, l - 2000).accepts(); // non-square
    create(1000, 3999, 2000, l, l - 2000).rejects(); // 2000^2 > d
    create(1000, 3999, 1999, l, l - 1999).accepts();
    // zero: no positivity check
    create(0, 0, 0, l, l).accepts();
    create(0, 5, 0, l, l).accepts();
    // full 128-bit: d0*d1 = (2^40)^2 -> m = 2^40
    let d = 1u64 << 40;
    create(d, d, d, l, l - d).accepts();
    create(d, d, d - 1, l, l - d + 1).rejects();
    // large product beyond u64 with huge m
    create(u64::MAX, u64::MAX - 1, u64::MAX - 1, l, l.wrapping_sub(u64::MAX - 1)).accepts();
    // d = MAX^2 exactly equals (m+1)^2 for m = MAX-1: strict upper bound rejects
    create(u64::MAX, u64::MAX, u64::MAX - 1, l, l.wrapping_sub(u64::MAX - 1)).rejects();
    // m+1 wraps to 0 -> upper bound 0: rejects
    create(u64::MAX, u64::MAX, u64::MAX, l, l.wrapping_sub(u64::MAX)).rejects();
}

#[test]
fn creation_requirements() {
    let l = PREMINT_REAL;
    create(1000, 4000, 2000, l - 1, l - 2000).rejects(); // issuance amount
    create(1000, 4000, 2000, l + 1, l - 2000).rejects();
    create(1000, 4000, 2000, l, l - 1999).rejects(); // output2 amount
    create(1000, 4000, 2000, l, l).rejects();
    // output2 asset not checked, scripts not checked
    create_with(2000, l, vec![out_s(A, 1000, other_script()), out_s(B, 4000, other_script()), out_s(LP, l - 2000, other_script())]).accepts();
    create_with(2000, l, vec![out(OTHER, 1000), out(B, 4000), out(OTHER, l - 2000)]).rejects();
    create_with(2000, l, vec![out(A, 1000), out(OTHER, 4000), out(OTHER, l - 2000)]).rejects();
    create_with(2000, l, vec![out(A, 1000), out(B, 4000)]).rejects();
    // no issuance on input 0
    Spend::new(CREATE)
        .param("ASSET0", &h(A)).param("ASSET1", &h(B))
        .param("OUT_A", "0").param("OUT_B", "1").param("OUT_LP", "2")
        .param("PREMINT", &PREMINT_REAL.to_string())
        .witness("INITIAL_LP", "2000")
        .tx(Tx { inputs: vec![inp(OTHER, 5000)], outputs: vec![out(A, 1000), out(B, 4000), out(OTHER, l - 2000)], index: 0, ..Default::default() })
        .rejects();
    // index of creation input is not checked; extra outputs / inputs allowed
    create_with(2000, l, vec![out(A, 1000), out(B, 4000), out(OTHER, l - 2000), out(LP, 2000)]).accepts();
}

#[allow(dead_code)]
fn _unused() { let _ = positions(Spend::new("fn main() {}")); }
