mod common;
use common::script::{be32, cmr_for, state_spk, tapdata_leaf};
use common::{Input, Output, Spend, Tx, sha256};
use std::collections::HashMap;

fn h(b: &[u8]) -> String { format!("0x{}", hex::encode(b)) }

const MATH_PARAMS: [(&str, &str); 3] = [("PRINCIPAL", "100000"), ("RATE_BPS", "1000"), ("COLLATERAL", "1000000")];

fn math(body: &str) -> Spend<'static> {
    let src = format!("use crate::lib::math::{{add, sub, min64, m, interest, total, q, u}}; fn main() {{ {body} }}");
    let mut s = Spend::new(&src);
    for (k, v) in MATH_PARAMS {
        s = s.param(k, v);
    }
    s
}

#[test]
fn add_sub_are_checked() {
    math("assert!(jet::eq_64(add(2, 3), 5));").accepts();
    math("assert!(jet::eq_64(add(18446744073709551615, 0), 18446744073709551615));").accepts();
    math("let _: u64 = add(18446744073709551615, 1);").rejects();
    math("assert!(jet::eq_64(sub(5, 5), 0));").accepts();
    math("let _: u64 = sub(4, 5);").rejects();
}

#[test]
fn min64_picks_smaller() {
    math("assert!(jet::eq_64(min64(3, 4), 3)); assert!(jet::eq_64(min64(4, 3), 3)); assert!(jet::eq_64(min64(4, 4), 4));").accepts();
}

#[test]
fn m_floors_checks_product_and_tolerates_zero_denominator() {
    math("assert!(jet::eq_64(m(7, 3, 2), 10));").accepts();
    math("assert!(jet::eq_64(m(5, 1000, 10000), 0));").accepts();
    math("assert!(jet::eq_64(m(5, 5, 0), 0));").accepts(); // divide_64 by zero is zero
    // Product exactly 2^64 - 1 fits; 2^32 * 2^32 does not even though the quotient would fit.
    math("assert!(jet::eq_64(m(4294967295, 4294967297, 1), 18446744073709551615));").accepts();
    math("let _: u64 = m(4294967296, 4294967296, 18446744073709551615);").rejects();
}

#[test]
fn interest_total_q_u() {
    math("assert!(jet::eq_64(interest(), 10000)); assert!(jet::eq_64(total(), 110000));").accepts();
    math("assert!(jet::eq_64(q(10000), 1000)); assert!(jet::eq_64(q(9), 0));").accepts();
    math("assert!(jet::eq_64(u(11000), 100000)); assert!(jet::eq_64(u(5000), 45454));").accepts();
}

// Importing lib::state flattens every parameter it uses, so they must be supplied.
fn state_params() -> HashMap<String, String> {
    let mut p: HashMap<String, String> = HashMap::new();
    for (k, v) in MATH_PARAMS {
        p.insert(k.to_string(), v.to_string());
    }
    p.insert("COLLATERAL_ASSET".to_string(), h(&[0xc1; 32]));
    p
}

fn st(src: &str) -> Spend<'static> {
    let mut s = Spend::new(src);
    for (k, v) in state_params() {
        s = s.param(&k, &v);
    }
    s
}

fn state_src(body: &str) -> String {
    format!(
        "use crate::lib::state::{{tapdata_leaf, bool_to_u256, state_script, internal_key}}; fn main() {{ {body} }}"
    )
}

#[test]
fn bool_to_u256_and_internal_key() {
    let src = state_src(
        "assert!(jet::eq_256(bool_to_u256(true), 1)); assert!(jet::eq_256(bool_to_u256(false), 0)); \
         assert!(jet::eq_256(internal_key(), 0x50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0));",
    );
    st(&src).accepts();
}

#[test]
fn tapdata_leaf_matches_tagged_hash() {
    let src = state_src("assert!(jet::eq_256(tapdata_leaf(witness::VALUE), witness::EXPECT));");
    let leaf = tapdata_leaf(&be32(42));
    st(&src).witness("VALUE", "42").witness("EXPECT", &h(&leaf)).accepts();
    st(&src).witness("VALUE", "43").witness("EXPECT", &h(&leaf)).rejects();
}

#[test]
fn state_script_matches_independent_taproot_computation() {
    let src = state_src("assert!(jet::eq_256(state_script(witness::A, witness::D), witness::EXPECT));");
    let cmr = cmr_for(&src, &state_params());
    for (a, d) in [(false, 110_000u64), (true, 110_000), (true, 99_000), (true, 0)] {
        let hash = sha256(&state_spk(cmr, a, d));
        let s = st(&src).witness("A", &a.to_string()).witness("D", &d.to_string());
        s.witness("EXPECT", &h(&hash)).accepts();
    }
    // A different debt or flag must not match.
    let hash = sha256(&state_spk(cmr, true, 99_000));
    st(&src).witness("A", "true").witness("D", "99001").witness("EXPECT", &h(&hash)).rejects();
    st(&src).witness("A", "false").witness("D", "99000").witness("EXPECT", &h(&hash)).rejects();
}

#[test]
fn native_tap_jets_match_independent_model() {
    use common::script::{branch_hash, leaf_hash, tweak_x};
    let src = "fn main() {
        assert!(jet::eq_256(jet::tapleaf_hash(), witness::LEAF));
    }";
    let cmr = cmr_for(src, &HashMap::new());
    Spend::new(src).witness("LEAF", &h(&leaf_hash(cmr))).accepts();

    let src = "fn main() {
        let a: u256 = witness::A;
        let b: u256 = witness::B;
        assert!(jet::eq_256(jet::build_tapbranch(a, b), witness::BRANCH));
    }";
    let (a, b) = ([0x30u8; 32], [0x10u8; 32]);
    Spend::new(src).witness("A", &h(&a)).witness("B", &h(&b)).witness("BRANCH", &h(&branch_hash(a, b))).accepts();
    let src = "fn main() {
        assert!(jet::eq_256(jet::build_taptweak(0x50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0, witness::ROOT), witness::X));
    }";
    Spend::new(src).witness("ROOT", &h(&a)).witness("X", &h(&tweak_x(a))).accepts();
}

fn asset(b: u8) -> String { h(&[b; 32]) }

#[test]
fn explicit_assert_helpers() {
    let tx = Tx {
        inputs: vec![
            Input { asset: [3; 32], amount: 50, script: vec![0x51, 1], ..Default::default() },
            Input { asset: [4; 32], amount: 1, ..Default::default() },
        ],
        outputs: vec![Output { asset: [5; 32], amount: 7, script: vec![0x52, 2] }, Output { asset: [6; 32], amount: 1, script: vec![0x6a, 0x01, 0xaa] }],
        ..Default::default()
    };
    let src = "use crate::lib::state::{assert_current_index, assert_input, assert_output, assert_input_token, assert_output_token, assert_burn, input_amount};
        fn main() {
            let a3: u256 = witness::A3;
            let a5: u256 = witness::A5;
            let h_in: u256 = witness::H_IN;
            let h_out: u256 = witness::H_OUT;
            assert_current_index(0);
            assert_input_token(0, a3, 50);
            assert_output_token(0, a5, 7);
            assert_input(0, a3, 50, h_in);
            assert_output(0, a5, 7, h_out);
            assert!(jet::eq_64(input_amount(0, a3, h_in), 50));
            assert_burn(1, 1, witness::A4_6);
        }";
    let mk = |tx: Tx| {
        st(src)
            .witness("A3", &asset(3))
            .witness("A5", &asset(5))
            .witness("H_IN", &h(&sha256(&[0x51, 1])))
            .witness("H_OUT", &h(&sha256(&[0x52, 2])))
            .witness("A4_6", &asset(4))
            .tx(tx)
    };
    // assert_burn needs the same asset on input and output: asset 4 in, 6 out must fail.
    mk(tx.clone()).rejects();
    let mut ok = tx.clone();
    ok.outputs[1].asset = [4; 32];
    mk(ok.clone()).accepts();
    let mut bad = ok.clone();
    bad.outputs[1].script = vec![0x52];
    mk(bad).rejects();
    let mut bad = ok.clone();
    bad.inputs[1].amount = 2;
    mk(bad).rejects();
    let mut bad = ok.clone();
    bad.outputs[0].amount = 8;
    mk(bad).rejects();
    let mut bad = ok.clone();
    bad.index = 1;
    mk(bad).rejects();
    let mut bad = ok;
    bad.inputs[0].script = vec![0x51, 9];
    mk(bad).rejects();
}
