mod common;
use common::{Input, Output, Spend, Tx};

fn run(body: &str) -> Spend<'static> {
    Spend::new(&format!(
        "use crate::lib::math::{{wsub, wadd, mul, low_only, bounded, fee_check, lt_mul, le_mul}};\n\
         use crate::lib::tx::{{assert_output_asset, assert_input_asset, assert_output_is_current_script, issuance_amount}};\n\
         fn main() {{ {body} }}"
    ))
}

#[test]
fn wsub_wraps() {
    run("assert!(jet::eq_64(wsub(5, 3), 2)); assert!(jet::eq_64(wsub(0, 1), 18446744073709551615));").accepts();
    run("assert!(jet::eq_64(wsub(5, 3), 3));").rejects();
}

#[test]
fn wadd_wraps() {
    run("assert!(jet::eq_64(wadd(2, 3), 5)); assert!(jet::eq_64(wadd(18446744073709551615, 1), 0));").accepts();
    run("assert!(jet::eq_64(wadd(2, 3), 6));").rejects();
}

#[test]
fn mul_is_full() {
    Spend::new("use crate::lib::math::mul; use std::lib::asserts::assert_eq_128; fn main() { assert_eq_128(mul(18446744073709551615, 18446744073709551615), 340282366920938463426481119284349108225); }").accepts();
}

#[test]
fn low_only_rejects_high() {
    run("assert!(jet::eq_64(low_only(7), 7));").accepts();
    run("let _x: u64 = low_only(18446744073709551616);").rejects();
}

#[test]
fn bounded_inclusive() {
    run("bounded(2, 10, 5, 4);").accepts(); // 20 <= 20 <= 30
    run("bounded(2, 10, 7, 4);").accepts(); // 20 <= 28 <= 30
    run("bounded(2, 10, 3, 10);").accepts(); // 20 <= 30 <= 30
    run("bounded(2, 10, 3, 6);").rejects(); // 18 < 20
    run("bounded(2, 10, 31, 1);").rejects(); // 31 > 30
    run("bounded(18446744073709551615, 10, 1, 1);").rejects(); // q+1 wraps to 0
}

#[test]
fn fee_check_cases() {
    run("fee_check(1000, 1100, 1000, 910, 3, 997, 1000);").accepts();
    run("fee_check(1000, 1100, 1000, 909, 3, 997, 1000);").rejects();
    run("fee_check(1152921504606846976, 1, 1, 1, 0, 0, 1000);").rejects(); // high limb
    run("fee_check(1, 1, 1, 1, 9223372036854775808, 9223372036854775808, 1);").rejects(); // carry
}

#[test]
fn compare_products() {
    run("assert!(lt_mul(2, 3, 2, 4)); assert!(le_mul(2, 3, 3, 2));").accepts();
    run("assert!(lt_mul(2, 3, 3, 2));").rejects();
    run("assert!(le_mul(4294967296, 4294967296, 18446744073709551615, 1));").rejects(); // 2^64 > 2^64-1
}

fn two_outputs() -> Tx {
    Tx {
        inputs: vec![Input { asset: [3; 32], script: vec![0x51, 0x01], ..Default::default() }],
        outputs: vec![
            Output { asset: [4; 32], amount: 1, script: vec![0x51, 0x01] },
            Output { asset: [5; 32], amount: 1, script: vec![0x51, 0x02] },
            Output::fee(1),
        ],
        ..Default::default()
    }
}

const H4: &str = "0x0404040404040404040404040404040404040404040404040404040404040404";
const H3: &str = "0x0303030303030303030303030303030303030303030303030303030303030303";

#[test]
fn asset_helpers() {
    run(&format!("assert_output_asset(0, {H4}); assert_input_asset(0, {H3});")).tx(two_outputs()).accepts();
    run(&format!("assert_output_asset(1, {H4});")).tx(two_outputs()).rejects();
    run(&format!("assert_input_asset(0, {H4});")).tx(two_outputs()).rejects();
    run(&format!("assert_output_asset(7, {H4});")).tx(two_outputs()).rejects();
}

#[test]
fn script_helper() {
    run("assert_output_is_current_script(0);").tx(two_outputs()).accepts();
    run("assert_output_is_current_script(1);").tx(two_outputs()).rejects();
    run("assert_output_is_current_script(9);").tx(two_outputs()).rejects();
}

#[test]
fn issuance_helper() {
    let mut t = two_outputs();
    t.inputs[0].issuance = Some(77);
    run("assert!(jet::eq_64(issuance_amount(0), 77));").tx(t).accepts();
    run("let _x: u64 = issuance_amount(0);").tx(two_outputs()).rejects();
    run("let _x: u64 = issuance_amount(3);").tx(two_outputs()).rejects();
}
