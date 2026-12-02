mod common;
use common::{Input, Spend, Tx};

const ASSET1: &str = "0x0101010101010101010101010101010101010101010101010101010101010101";

// lib/checks.simf refers to param::USER_PUBKEY, so every program importing it needs the param.
fn sp(src: &str) -> Spend<'_> {
    Spend::new(src).param("USER_PUBKEY", "@PK1")
}

#[test]
fn index_helpers() {
    sp("use crate::lib::checks::assert_index_is_0_or_1; fn main() { assert_index_is_0_or_1() }").accepts();
    sp("use crate::lib::checks::assert_index_is_0; fn main() { assert_index_is_0() }").accepts();
    let two = Tx { inputs: vec![Input::default(), Input::default(), Input::default()], index: 2, ..Default::default() };
    sp("use crate::lib::checks::assert_index_is_0_or_1; fn main() { assert_index_is_0_or_1() }").tx(two.clone()).rejects();
    let one = Tx { inputs: vec![Input::default(), Input::default()], index: 1, ..Default::default() };
    sp("use crate::lib::checks::assert_index_is_0_or_1; fn main() { assert_index_is_0_or_1() }").tx(one.clone()).accepts();
    sp("use crate::lib::checks::assert_index_is_0; fn main() { assert_index_is_0() }").tx(one).rejects();
}

#[test]
fn input_script_equality() {
    let src = "use crate::lib::checks::assert_inputs_share_script; fn main() { assert_inputs_share_script() }";
    let two = Tx { inputs: vec![Input::default(), Input::default()], ..Default::default() };
    sp(src).tx(two).accepts();
    let diff = Tx { inputs: vec![Input::default(), Input { script: vec![0x53], ..Default::default() }], ..Default::default() };
    sp(src).tx(diff).rejects();
    // missing input 1
    sp(src).rejects();
}

#[test]
fn output_and_input_asset_helpers() {
    let src = format!("use crate::lib::checks::{{assert_output_asset, assert_input_asset}}; fn main() {{ assert_output_asset(0, {a}, 99000); assert_input_asset(0, {a}, 100000); }}", a = ASSET1);
    sp(&src).accepts();
    sp(&src.replace("99000", "98999")).rejects();
    sp(&src.replace("100000", "99999")).rejects();
    sp(&src.replace("assert_output_asset(0,", "assert_output_asset(5,")).rejects();
}

#[test]
fn output_full_checks_script() {
    // default output script is [0x52]
    let hsh = format!("0x{}", hex::encode(common::sha256(&[0x52])));
    let src = format!("use crate::lib::checks::assert_output_full; fn main() {{ assert_output_full(0, {}, {}, 99000); }}", hsh, ASSET1);
    sp(&src).accepts();
    let other = format!("0x{}", hex::encode(common::sha256(&[0x53])));
    sp(&src.replace(&hsh, &other)).rejects();
    sp(&src.replace("99000", "1")).rejects();
}

#[test]
fn verify_user_helper() {
    let src = "use crate::lib::checks::verify_user; fn main() { verify_user(witness::S) }";
    sp(src).witness("S", "@SIG1").accepts();
    sp(src).witness("S", "@SIG2").rejects();
    sp(src).witness("S", "@INVALID").rejects();
}
