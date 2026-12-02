mod common;
use common::{Input, Output, Spend, Tx};

fn ok(body: &str) {
    let src = format!(
        "use crate::lib::math::{{wadd, wsub, mul, mul_low_checked, fee_adjusted, swap_invariant, bounded, sqrt_bounds, deposit_ratio, premint}}; \
         use crate::lib::io::{{output_has_asset, output_is_self, issuance_amount_input0, removal_check}}; \
         fn main() {{ {body} }}"
    );
    Spend::new(&src).accepts();
}
fn bad(body: &str) {
    let src = format!(
        "use crate::lib::math::{{wadd, wsub, mul, mul_low_checked, fee_adjusted, swap_invariant, bounded, sqrt_bounds, deposit_ratio, premint}}; \
         use crate::lib::io::{{output_has_asset, output_is_self, issuance_amount_input0, removal_check}}; \
         fn main() {{ {body} }}"
    );
    Spend::new(&src).rejects();
}

#[test]
fn wrapping_ops() {
    ok("assert!(jet::eq_64(wadd(18446744073709551615, 2), 1));");
    ok("assert!(jet::eq_64(wsub(1, 2), 18446744073709551615));");
    ok("assert!(jet::eq_64(wsub(5, 2), 3));");
    ok("assert!(jet::eq_64(premint(), 2000000000000000));");
}
#[test]
fn full_products() {
    ok("let (h, l): (u64, u64) = <u128>::into(mul(18446744073709551615, 18446744073709551615)); assert!(jet::eq_64(h, 18446744073709551614)); assert!(jet::eq_64(l, 1));");
    ok("assert!(jet::eq_64(mul_low_checked(3, 4), 12));");
    bad("let _: u64 = mul_low_checked(4294967296, 4294967296);");
    ok("assert!(jet::eq_64(mul_low_checked(4294967295, 4294967297), 18446744073709551615));");
}
#[test]
fn fee_helper() {
    ok("assert!(jet::eq_64(fee_adjusted(10, 20, 3, 997), 19970));");
    bad("let _: u64 = fee_adjusted(9223372036854775808, 0, 2, 0);");
    bad("let _: u64 = fee_adjusted(4611686018427387904, 4611686018427387904, 2, 2);"); // carry
    ok("assert!(jet::eq_64(fee_adjusted(4611686018427387904, 4611686018427387903, 2, 2), 18446744073709551614));");
}
#[test]
fn swap_inv() {
    ok("swap_invariant(1000, 1100, 1000, 910, 3, 997, 1000);");
    bad("swap_invariant(1000, 1100, 1000, 909, 3, 997, 1000);");
    bad("swap_invariant(9223372036854775808, 1, 1, 1, 0, 0, 2);"); // r*D high limb
}
#[test]
fn bounded_inclusive() {
    ok("bounded(10, 3, 5, 6);"); // 30 <= 30 <= 33
    ok("bounded(9, 3, 5, 6);"); // 27 <= 30 <= 30 (floor-1 on integral ratio)
    bad("bounded(8, 3, 5, 6);");
    bad("bounded(11, 3, 5, 6);");
    ok("bounded(3, 4, 3, 5);"); // 12 <= 15 <= 16 floor of 3.75
    bad("bounded(4, 4, 3, 5);"); // ceil at nonintegral ratio is not allowed
    bad("bounded(18446744073709551615, 1, 5, 1);"); // (q+1) wraps to 0
}
#[test]
fn sqrt_and_deposit() {
    ok("sqrt_bounds(2, 6);");
    ok("sqrt_bounds(2, 4);");
    bad("sqrt_bounds(1, 4);"); // strict upper
    bad("sqrt_bounds(3, 6);");
    ok("deposit_ratio(100, 200, 1000, 2000);");
    bad("deposit_ratio(100, 199, 1000, 2000);");
    ok("deposit_ratio(1, 1, 3, 4);"); // 3 <= 4 < 6, floor(4/3)=1
    bad("deposit_ratio(1, 2, 3, 4);");
    bad("deposit_ratio(0, 0, 0, 0);"); // empty pool rejects
}
fn io_tx() -> Tx {
    Tx {
        inputs: vec![
            Input { issuance: Some(5), ..Default::default() },
            Input { asset: [7; 32], ..Default::default() },
        ],
        outputs: vec![
            Output { asset: [7; 32], amount: 10, script: vec![0x51] },
            Output { asset: [8; 32], amount: 11, script: vec![0x52] },
        ],
        ..Default::default()
    }
}
fn run(body: &str, t: Tx) -> Spend<'static> {
    let src = format!(
        "use crate::lib::io::{{output_has_asset, output_is_self, issuance_amount_input0, removal_check}}; use crate::lib::math::premint; fn main() {{ {body} }}"
    );
    Spend::new(&src).tx(t)
}
#[test]
fn io_helpers() {
    let a7 = "0x0707070707070707070707070707070707070707070707070707070707070707";
    run(&format!("output_has_asset(0, {a7});"), io_tx()).accepts();
    run(&format!("output_has_asset(1, {a7});"), io_tx()).rejects();
    run(&format!("output_has_asset(5, {a7});"), io_tx()).rejects();
    run("output_is_self(0);", io_tx()).accepts();
    run("output_is_self(1);", io_tx()).rejects();
    run("assert!(jet::eq_64(issuance_amount_input0(), 5));", io_tx()).accepts();
    let mut t = io_tx();
    t.inputs[0].issuance = None;
    run("let _: u64 = issuance_amount_input0();", t).rejects();
    // removal_check: r=1000,n=900,p=100; l in input0 amount, l' output1 amount, user LP input1
    let t = |l: u64, l2: u64, asset: u8| Tx {
        inputs: vec![
            Input { amount: l, ..Default::default() },
            Input { asset: [asset; 32], ..Default::default() },
        ],
        outputs: vec![Output { amount: 1, ..Default::default() }, Output { amount: l2, ..Default::default() }],
        ..Default::default()
    };
    let lp = "0x0101010101010101010101010101010101010101010101010101010101010101";
    let l = 2_000_000_000_000_000u64 - 1000;
    let call = format!("removal_check(1000, 900, 0, 1, 1, {lp});");
    run(&call, t(l, l + 100, 1)).accepts();
    run(&call, t(l, l + 99, 1)).rejects();
    run(&call, t(l, l + 100, 2)).rejects();
    run(&format!("removal_check(1000, 1000, 0, 1, 1, {lp});"), t(l, l, 1)).rejects();
}
#[allow(dead_code)]
fn unused() { let _ = (ok as fn(&str), bad as fn(&str)); }
