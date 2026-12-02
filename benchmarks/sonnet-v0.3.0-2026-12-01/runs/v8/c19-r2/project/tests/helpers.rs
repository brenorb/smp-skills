mod common;
use common::{Input, Output, Spend, Tx};

const G_X: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const B_X: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

fn u256(n: u64) -> String {
    format!("0x{n:064x}")
}

fn run(imports: &str, body: &str) -> Spend<'static> {
    Spend::new(&format!("{imports}\nfn main() {{ {body} }}"))
}

#[test]
fn exact_ratio_cases() {
    let imp = "use crate::lib::math::exact_ratio;";
    run(imp, "exact_ratio(30, 10, 3)").accepts();
    run(imp, "exact_ratio(0, 10, 0)").accepts();
    run(imp, "exact_ratio(31, 10, 3)").rejects();
    run(imp, "exact_ratio(30, 10, 4)").rejects();
    run(imp, "exact_ratio(29, 10, 3)").rejects();
    // b = 0: div_mod returns (0, a): passes only for a = 0, n = 0
    run(imp, "exact_ratio(0, 0, 0)").accepts();
    run(imp, "exact_ratio(5, 0, 0)").rejects();
    run(imp, "exact_ratio(0, 0, 1)").rejects();
    // no overflow trouble at the top of the range
    run(imp, "exact_ratio(18446744073709551615, 1, 18446744073709551615)").accepts();
}

#[test]
fn base_and_next_index() {
    let imp = "use crate::lib::outputs::{base_index, next_index};";
    run(imp, "assert!(jet::eq_32(base_index(true), 1)); assert!(jet::eq_32(next_index(true), 2)); assert!(jet::eq_32(base_index(false), 0)); assert!(jet::eq_32(next_index(false), 1));").accepts();
    run(imp, "assert!(jet::eq_32(base_index(false), 1))").rejects();
}

#[test]
fn explicit_output_and_burn() {
    let imp = "use crate::lib::outputs::{assert_explicit_output, assert_burn, assert_burn_datum};";
    let tx = Tx {
        outputs: vec![
            Output { asset: [9; 32], amount: 7, script: vec![0x6a] },
            Output { asset: [9; 32], amount: 7, script: vec![0x6a, 0x01, 0x05] },
            Output { asset: [9; 32], amount: 7, script: vec![0x51] },
            Output::fee(1_000),
        ],
        ..Default::default()
    };
    let nine = format!("0x{}", "09".repeat(32));
    run(imp, &format!("assert_explicit_output(2, {nine}, 7)")).tx(tx.clone()).accepts();
    run(imp, &format!("assert_explicit_output(2, {nine}, 8)")).tx(tx.clone()).rejects();
    run(imp, &format!("assert_explicit_output(2, {}, 7)", u256(1))).tx(tx.clone()).rejects();
    run(imp, "assert_burn_datum(0)").tx(tx.clone()).accepts();
    run(imp, "assert_burn_datum(1)").tx(tx.clone()).accepts();
    run(imp, "assert_burn_datum(2)").tx(tx.clone()).rejects();
    run(imp, "assert_burn_datum(9)").tx(tx.clone()).rejects();
    run(imp, &format!("assert_burn(0, {nine}, 7)")).tx(tx.clone()).accepts();
    run(imp, &format!("assert_burn(1, {nine}, 7)")).tx(tx.clone()).accepts();
    run(imp, &format!("assert_burn(2, {nine}, 7)")).tx(tx.clone()).rejects();
    run(imp, &format!("assert_burn(0, {nine}, 6)")).tx(tx).rejects();
}

#[test]
fn withdraw_helper() {
    let imp = "use crate::lib::withdraw::withdraw;";
    let a = format!("0x{}", "11".repeat(32));
    let tx = |inp: u64, change_amt: u64| Tx {
        inputs: vec![Input { asset: [0x11; 32], amount: inp, ..Default::default() }],
        outputs: vec![Output { asset: [0x11; 32], amount: change_amt, script: vec![0x51] }, Output::fee(1_000)],
        ..Default::default()
    };
    run(imp, &format!("withdraw(true, {a}, 30)")).tx(tx(100, 70)).accepts();
    run(imp, &format!("withdraw(true, {a}, 100)")).tx(tx(100, 0)).accepts();
    run(imp, &format!("withdraw(true, {a}, 101)")).tx(tx(100, 0)).rejects();
    run(imp, &format!("withdraw(true, {a}, 30)")).tx(tx(100, 69)).rejects();
    run(imp, &format!("withdraw(false, {a}, 100)")).tx(tx(100, 5)).accepts();
    run(imp, &format!("withdraw(false, {a}, 99)")).tx(tx(100, 5)).rejects();
    // nominal asset is not compared with input asset, but output change asset is
    run(imp, &format!("withdraw(true, {}, 30)", u256(2))).tx(tx(100, 70)).rejects();
    let mut t = tx(100, 70);
    t.inputs[0].asset = [0x77; 32];
    run(imp, &format!("withdraw(true, {a}, 30)")).tx(t.clone()).accepts();
    run(imp, &format!("withdraw(false, {a}, 100)")).tx(t).accepts();
    // must run at input 0
    let mut t = tx(100, 70);
    t.inputs.push(Input::default());
    t.index = 1;
    run(imp, &format!("withdraw(false, {a}, 100)")).tx(t).rejects();
}

#[test]
fn commitment_matching() {
    let imp = "use crate::lib::confidential::assert_commitment_matches;";
    // generate(1) = G, y even => parity 0. Parity 1 is the negation: also accepted.
    run(imp, &format!("assert_commitment_matches((0, {G_X}), jet::generate({}))", u256(1))).accepts();
    run(imp, &format!("assert_commitment_matches((1, {G_X}), jet::generate({}))", u256(1))).accepts();
    // different scalar: different x
    run(imp, &format!("assert_commitment_matches((0, {G_X}), jet::generate({}))", u256(2))).rejects();
    // x not on curve / different x
    run(imp, &format!("assert_commitment_matches((0, {B_X}), jet::generate({}))", u256(1))).rejects();
    // negated built point also accepted
    run(imp, &format!("assert_commitment_matches((1, {G_X}), jet::gej_negate(jet::generate({})))", u256(1))).accepts();
}

#[test]
fn commitment_constructors() {
    let imp = "use crate::lib::confidential::{asset_commitment, value_commitment};";
    let t = u256(0x1234);
    // asset_commitment(token, abf) == hash_to_curve(token) + abf*G
    run(imp, &format!(
        "assert!(jet::gej_equiv(asset_commitment({t}, {a}), jet::gej_add((jet::hash_to_curve({t}), 1), jet::generate({a}))))",
        a = u256(5)
    )).accepts();
    // value_commitment == abf-commitment + vbf*G (scale by 1 is identity)
    run(imp, &format!(
        "assert!(jet::gej_equiv(value_commitment({t}, {a}, {v}), jet::gej_add(asset_commitment({t}, {a}), jet::generate({v}))))",
        a = u256(5), v = u256(9)
    )).accepts();
    run(imp, &format!(
        "assert!(jet::gej_equiv(value_commitment({t}, {a}, {v}), asset_commitment({t}, {a})))",
        a = u256(5), v = u256(9)
    )).rejects();
    // different token => different point
    run(imp, &format!(
        "assert!(jet::gej_equiv(asset_commitment({t}, {a}), asset_commitment({t2}, {a})))",
        a = u256(5), t2 = u256(0x1235)
    )).rejects();
}

#[test]
fn explicit_token_positions() {
    let imp = "use crate::lib::confidential::assert_token;";
    let tok = format!("0x{}", "55".repeat(32));
    let z = u256(0);
    let tx = |a: [u8; 32], amt: u64| Tx {
        inputs: vec![Input { asset: a, amount: amt, ..Default::default() }],
        outputs: vec![Output { asset: a, amount: amt, script: vec![0x51] }, Output::fee(1_000)],
        ..Default::default()
    };
    for is_input in ["true", "false"] {
        let body = format!("assert_token({is_input}, 0, {tok}, {z}, {z})");
        run(imp, &body).tx(tx([0x55; 32], 1)).accepts();
        run(imp, &body).tx(tx([0x56; 32], 1)).rejects();
        run(imp, &body).tx(tx([0x55; 32], 2)).rejects();
        run(imp, &body).tx(tx([0x55; 32], 0)).rejects();
        run(imp, &format!("assert_token({is_input}, 5, {tok}, {z}, {z})")).tx(tx([0x55; 32], 1)).rejects();
    }
}
