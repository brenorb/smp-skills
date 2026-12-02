mod common;
use common::{Input, Output, Spend, Tx};

fn run(src: &str) -> Spend<'_> {
    Spend::new(src)
}

#[test]
fn exact_ratio_helper() {
    let f = |a: u64, b: u64, n: u64| {
        format!("use crate::lib::math::exact_ratio; fn main() {{ exact_ratio({a}, {b}, {n}); }}")
    };
    run(&f(500, 100, 5)).accepts();
    run(&f(0, 100, 0)).accepts();
    run(&f(501, 100, 5)).rejects(); // remainder
    run(&f(500, 100, 4)).rejects(); // quotient
    run(&f(0, 0, 0)).accepts(); // b = 0: (0, a)
    run(&f(5, 0, 0)).rejects();
    run(&f(0, 0, 1)).rejects();
    run(&f(18446744073709551615, 1, 18446744073709551615)).accepts();
}

#[test]
fn change_offset_helper() {
    run("use crate::lib::math::change_offset; fn main() { assert!(jet::eq_32(change_offset(true), 1)); assert!(jet::eq_32(change_offset(false), 0)); }").accepts();
    run("use crate::lib::math::change_offset; fn main() { assert!(jet::eq_32(change_offset(true), 0)); }").rejects();
}

fn tx_with(outs: Vec<Output>) -> Tx {
    Tx { outputs: outs, ..Default::default() }
}

#[test]
fn outputs_helpers() {
    let e = Output { asset: [7; 32], amount: 9, script: vec![0x51] };
    let src = "use crate::lib::outputs::assert_explicit_output; fn main() { assert_explicit_output(0, 0x0707070707070707070707070707070707070707070707070707070707070707, 9); }";
    run(src).tx(tx_with(vec![e.clone()])).accepts();
    run(src).tx(tx_with(vec![Output { amount: 8, ..e.clone() }])).rejects();
    run(src).tx(tx_with(vec![Output { asset: [6; 32], ..e.clone() }])).rejects();
    run(src).tx(tx_with(vec![])).rejects();

    let burn = "use crate::lib::outputs::assert_burn; fn main() { assert_burn(0, 0x0707070707070707070707070707070707070707070707070707070707070707, 9); }";
    run(burn).tx(tx_with(vec![Output { script: vec![0x6a], ..e.clone() }])).accepts();
    run(burn).tx(tx_with(vec![Output { script: vec![0x6a, 0x02, 0xab, 0xcd], ..e.clone() }])).accepts();
    run(burn).tx(tx_with(vec![e.clone()])).rejects();
    run(burn).tx(tx_with(vec![Output { script: vec![0x6a], amount: 10, ..e.clone() }])).rejects();

    let same = "use crate::lib::outputs::assert_same_output_script; fn main() { assert_same_output_script(0, 1); }";
    run(same).tx(tx_with(vec![e.clone(), e.clone()])).accepts();
    run(same).tx(tx_with(vec![e.clone(), Output { script: vec![0x52], ..e.clone() }])).rejects();

    let inp = "use crate::lib::outputs::assert_output_script_is_input_script; fn main() { assert_output_script_is_input_script(0, 0); }";
    run(inp).tx(tx_with(vec![Output { script: vec![0x51], ..e.clone() }])).accepts(); // input script 0x51
    run(inp).tx(tx_with(vec![Output { script: vec![0x52], ..e.clone() }])).rejects();
    let _ = Input::default();
}

#[test]
fn withdraw_helper() {
    let src = |change: bool, amount: u64| {
        format!("use crate::lib::withdraw::withdraw; fn main() {{ withdraw({change}, 0x0707070707070707070707070707070707070707070707070707070707070707, {amount}); }}")
    };
    let input = |amt: u64| Input { amount: amt, asset: [1; 32], ..Default::default() };
    let change_out = |amt: u64| Output { asset: [7; 32], amount: amt, script: vec![0x51] };
    let tx = |inp: Input, o: Output| Tx { inputs: vec![inp], outputs: vec![o], ..Default::default() };
    run(&src(true, 40)).tx(tx(input(100), change_out(60))).accepts();
    run(&src(true, 100)).tx(tx(input(100), change_out(0))).accepts(); // zero change
    run(&src(true, 40)).tx(tx(input(100), change_out(59))).rejects();
    run(&src(true, 101)).tx(tx(input(100), change_out(0))).rejects(); // borrow
    run(&src(true, 40)).tx(tx(input(100), Output { script: vec![0x53], ..change_out(60) })).rejects();
    run(&src(true, 40)).tx(tx(input(100), Output { asset: [8; 32], ..change_out(60) })).rejects();
    run(&src(false, 100)).tx(tx(input(100), change_out(1))).accepts(); // no change output requirement
    run(&src(false, 99)).tx(tx(input(100), change_out(1))).rejects();
    // not index 0
    let two = Tx { inputs: vec![input(100), input(100)], outputs: vec![change_out(60)], index: 1, ..Default::default() };
    run(&src(true, 40)).tx(two).rejects();
}

#[test]
fn secp_commitment_helper_rejects_garbage() {
    // x = 5 is not on the curve for any of the sign bits tried by decompress; decompression failure rejects.
    let src = "use crate::lib::secp::assert_commitment_matches; fn main() { assert_commitment_matches((0, 0), ((0, 0), 1)); }";
    run(src).rejects();
}

#[test]
fn secp_commitment_helper_generator_point() {
    // G: x = 79be..., y even. Built as scalar 1 * G through jet::generate.
    let x = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let mk = |parity: u8| format!("use crate::lib::secp::assert_commitment_matches; fn main() {{ assert_commitment_matches(({parity}, {x}), jet::generate(1)); }}");
    run(&mk(0)).accepts();
    run(&mk(1)).accepts(); // negated y is accepted
    // wrong x
    let bad = format!("use crate::lib::secp::assert_commitment_matches; fn main() {{ assert_commitment_matches((0, {x}), jet::generate(2)); }}");
    run(&bad).rejects();
}

#[test]
fn reissuance_explicit_helper() {
    let src = "use crate::lib::reissuance::verify_reissuance; fn main() { verify_reissuance(0x2121212121212121212121212121212121212121212121212121212121212121, 0, 0, (Right(0x2121212121212121212121212121212121212121212121212121212121212121), Right(1))); }";
    run(src).accepts();
    let wrong_id = src.replacen("(Right(0x21", "(Right(0x22", 1).replacen("212121, 0, 0, (Right(0x22", "212121, 0, 0, (Right(0x22", 1);
    run(&wrong_id).rejects();
    let amt2 = src.replace("Right(1)", "Right(2)");
    run(&amt2).rejects();
    let mixed = src.replace("Right(1)", "Left((0, 0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798))");
    run(&mixed).rejects();
}

#[test]
fn reissuance_commitment_builders() {
    // V - A == vbf*G given scale(1, A) == A
    let src = "use crate::lib::reissuance::{expected_asset_commitment, expected_value_commitment};
        fn main() {
            let a: Gej = expected_asset_commitment(0x2121212121212121212121212121212121212121212121212121212121212121, 5);
            let direct: Gej = jet::gej_add((jet::hash_to_curve(0x2121212121212121212121212121212121212121212121212121212121212121), 1), jet::generate(5));
            assert!(jet::gej_equiv(a, direct));
            let v: Gej = expected_value_commitment(a, 7);
            let expect: Gej = jet::gej_add(a, jet::generate(7));
            assert!(jet::gej_equiv(v, expect));
        }";
    run(src).accepts();
    let bad = src.replace("generate(7));\n            assert!", "generate(8));\n            assert!");
    run(&bad).rejects();
}
