mod common;
mod kit;

use common::{Spend, Tx, sha256};
use kit::*;

fn prog(imports: &str, body: &str) -> String {
    format!("{imports}\nfn main() {{ {body} }}")
}
fn run(imports: &str, body: &str) -> Spend<'static> {
    with_params(Spend::new(&prog(imports, body)))
}

const MATH: &str = "use crate::lib::math::{mdiv, min_64, interest, total_debt, protocol_share, unlocked, paid_so_far};";

#[test]
fn mdiv_semantics() {
    run(MATH, "assert!(jet::eq_64(mdiv(10, 10, 3), 33));").accepts();
    // zero denominator succeeds with zero
    run(MATH, "assert!(jet::eq_64(mdiv(10, 10, 0), 0));").accepts();
    // product fits although quotient trivially fits
    run(MATH, "assert!(jet::eq_64(mdiv(18446744073709551615, 1, 1), 18446744073709551615));").accepts();
    // product does not fit u64: rejected even though quotient would fit
    run(MATH, "let _: u64 = mdiv(4294967296, 4294967296, 18446744073709551615);").rejects();
    run(MATH, "let _: u64 = mdiv(18446744073709551615, 2, 0);").rejects();
}

#[test]
fn min_and_derived_amounts() {
    run(MATH, "assert!(jet::eq_64(min_64(3, 5), 3)); assert!(jet::eq_64(min_64(5, 3), 3)); assert!(jet::eq_64(min_64(4, 4), 4));").accepts();
    run(MATH, "assert!(jet::eq_64(interest(), 100));").accepts();
    run(MATH, "assert!(jet::eq_64(total_debt(), 1100));").accepts();
    run(MATH, "assert!(jet::eq_64(protocol_share(100), 10)); assert!(jet::eq_64(protocol_share(9), 0)); assert!(jet::eq_64(protocol_share(19), 1));").accepts();
    run(MATH, "assert!(jet::eq_64(unlocked(550), 500)); assert!(jet::eq_64(unlocked(50), 45)); assert!(jet::eq_64(unlocked(0), 0));").accepts();
    run(MATH, "assert!(jet::eq_64(paid_so_far(1000), 100)); assert!(jet::eq_64(paid_so_far(1100), 0));").accepts();
    run(MATH, "let _: u64 = paid_so_far(1101);").rejects();
}

#[test]
fn math_overflow_with_other_deployments() {
    // P*R overflows u64 => I rejects; P + I carry rejects
    let s = prog(MATH, "let _: u64 = total_debt();");
    let base = Spend::new(&s);
    let mut sp = base;
    for (n, v) in params() {
        let v = match n {
            "P" => "4294967296".to_string(),
            "R" => "4294967296".to_string(),
            _ => v,
        };
        sp = sp.param(n, &v);
    }
    sp.rejects();
    let mut sp = Spend::new(&s);
    for (n, v) in params() {
        let v = match n {
            "P" => "18446744073709551615".to_string(),
            "R" => "10000".to_string(),
            _ => v,
        };
        sp = sp.param(n, &v);
    }
    // I = P, T = 2P carries
    sp.rejects();
    // R=0: I=0, T=P
    let mut sp = Spend::new(&prog(MATH, "assert!(jet::eq_64(total_debt(), 1000)); assert!(jet::eq_64(interest(), 0));"));
    for (n, v) in params() {
        sp = sp.param(n, if n == "R" { "0" } else { &v });
    }
    sp.accepts();
}

const STATE: &str = "use crate::lib::state::{leaf, bool_to_256, u64_to_256, state_script};";

#[test]
fn state_helpers() {
    run(STATE, "assert!(jet::eq_256(bool_to_256(true), 1)); assert!(jet::eq_256(bool_to_256(false), 0));").accepts();
    run(STATE, "assert!(jet::eq_256(u64_to_256(18446744073709551615), 0x000000000000000000000000000000000000000000000000ffffffffffffffff));").accepts();
    run(STATE, "assert!(jet::eq_256(u64_to_256(258), 0x0000000000000000000000000000000000000000000000000000000000000102));").accepts();
    // leaf(0): independently computed tagged hash
    let tag = sha256(b"TapData");
    let expected = sha256(&[tag.as_slice(), tag.as_slice(), &[0u8; 32]].concat());
    run(STATE, &format!("assert!(jet::eq_256(leaf(0), {}));", hex32(&expected))).accepts();
    run(STATE, &format!("assert!(jet::eq_256(leaf(0), {}));", hex32(&[0u8; 32]))).rejects();
}

#[test]
fn state_script_matches_independent_model() {
    // The expected hash would change the CMR, so compare against the input's real script hash.
    for (active, d) in [(true, 777u64), (false, 0), (true, u64::MAX)] {
        let body = format!("assert!(jet::eq_256(state_script({active}, {d}), unwrap(jet::input_script_hash(0))));");
        let source = prog(STATE, &body);
        let c = kit::cmr(&source);
        let mut tx = Tx::default();
        tx.inputs[0].script = state(&c, active, d);
        with_params(Spend::new(&source)).tx(tx.clone()).accepts();
        // a different state does not match
        tx.inputs[0].script = state(&c, !active, d);
        with_params(Spend::new(&source)).tx(tx).rejects();
    }
}

const CHECKS: &str = "use crate::lib::checks::{assert_current_index, assert_input_script, assert_output_script, assert_output, assert_input, assert_burn, assert_preserve_nft, validate_collateral};";

fn two_in_two_out() -> Tx {
    Tx {
        inputs: vec![inp(CA, 1000, plain(20)), inp(BN, 1, plain(21))],
        outputs: vec![out(PA, 5, plain(22)), burn(BN, 1)],
        ..Default::default()
    }
}

#[test]
fn check_helpers() {
    let tx = || two_in_two_out();
    run(CHECKS, "assert_current_index(0);").tx(tx()).accepts();
    run(CHECKS, "assert_current_index(1);").tx(tx()).rejects();
    let h20 = hex32(&sha256(&plain(20)));
    let h22 = hex32(&sha256(&plain(22)));
    run(CHECKS, &format!("assert_input_script(0, {h20});")).tx(tx()).accepts();
    run(CHECKS, &format!("assert_input_script(1, {h20});")).tx(tx()).rejects();
    run(CHECKS, "assert_input_script(7, 0);").tx(tx()).rejects();
    run(CHECKS, &format!("assert_output_script(0, {h22});")).tx(tx()).accepts();
    run(CHECKS, &format!("assert_output_script(1, {h22});")).tx(tx()).rejects();
    let ca = hex32(&id(CA));
    let pa = hex32(&id(PA));
    let bn = hex32(&id(BN));
    run(CHECKS, &format!("assert_input(0, {ca}, 1000, {h20});")).tx(tx()).accepts();
    run(CHECKS, &format!("assert_input(0, {ca}, 999, {h20});")).tx(tx()).rejects();
    run(CHECKS, &format!("assert_input(0, {pa}, 1000, {h20});")).tx(tx()).rejects();
    run(CHECKS, &format!("assert_output(0, {pa}, 5, {h22});")).tx(tx()).accepts();
    run(CHECKS, &format!("assert_output(0, {pa}, 6, {h22});")).tx(tx()).rejects();
    run(CHECKS, &format!("assert_output(0, {ca}, 5, {h22});")).tx(tx()).rejects();
    run(CHECKS, &format!("assert_output(0, {pa}, 5, {h20});")).tx(tx()).rejects();
    // burn: input 1 -> null-datum output 1
    run(CHECKS, &format!("assert_burn(1, 1, {bn});")).tx(tx()).accepts();
    run(CHECKS, &format!("assert_burn(1, 0, {bn});")).tx(tx()).rejects(); // output 0 is not null datum
    run(CHECKS, &format!("assert_burn(0, 1, {bn});")).tx(tx()).rejects();
    let mut big = tx();
    big.inputs[1].amount = 2;
    big.outputs[1].amount = 2;
    run(CHECKS, &format!("assert_burn(1, 1, {bn});")).tx(big).rejects(); // amount must be one
    let mut wrong = tx();
    wrong.outputs[1].amount = 2;
    run(CHECKS, &format!("assert_burn(1, 1, {bn});")).tx(wrong).rejects();
    // preserve NFT
    let mut keep = tx();
    keep.outputs[0] = out(BN, 1, plain(30));
    run(CHECKS, &format!("assert_preserve_nft(1, 0, {bn});")).tx(keep.clone()).accepts();
    keep.outputs[0].amount = 2;
    run(CHECKS, &format!("assert_preserve_nft(1, 0, {bn});")).tx(keep).rejects();
    run(CHECKS, &format!("assert_preserve_nft(1, 0, {bn});")).tx(tx()).rejects();
}

#[test]
fn validate_collateral_helper() {
    // c + U(T-d) == C; d=550 => c=500; d=1100 => c=1000
    let body = |d: u64| format!("let c: u64 = validate_collateral(0, {d}); assert!(jet::eq_64(c, 500));");
    for (d, c, ok) in [(550u64, 500u64, true), (550, 501, false), (1100, 1000, true), (1100, 999, false), (1101, 1000, false)] {
        let source = prog(CHECKS, &body(d).replace("500", &c.to_string()));
        let k = kit::cmr(&source);
        let mut tx = Tx::default();
        tx.inputs[0] = inp(CA, c, state(&k, true, d));
        let sp = with_params(Spend::new(&source)).tx(tx.clone());
        if ok { sp.accepts() } else { sp.rejects() }
        if ok {
            // inactive-flag script is rejected
            tx.inputs[0].script = state(&k, false, d);
            with_params(Spend::new(&source)).tx(tx.clone()).rejects();
            tx.inputs[0] = inp(PA, c, state(&k, true, d));
            with_params(Spend::new(&source)).tx(tx).rejects();
        }
    }
}

const VAULT: &str = "use crate::lib::vault::{lender_script, protocol_script, vault_input_amount, apply_vault_rules};";

#[test]
fn vault_script_selection() {
    let lf = hex32(&sha256(&plain(LF)));
    let la = hex32(&sha256(&plain(LA)));
    let ff = hex32(&sha256(&plain(FF)));
    let fa = hex32(&sha256(&plain(FA)));
    run(VAULT, &format!("assert!(jet::eq_256(lender_script(5, 5), {lf})); assert!(jet::eq_256(lender_script(6, 5), {la}));")).accepts();
    run(VAULT, &format!("assert!(jet::eq_256(protocol_script(10), {ff})); assert!(jet::eq_256(protocol_script(9), {fa})); assert!(jet::eq_256(protocol_script(11), {fa}));")).accepts();
    run(VAULT, &format!("assert!(jet::eq_256(protocol_script(10), {fa}));")).rejects();
}

#[test]
fn vault_input_amount_helper() {
    let la = hex32(&sha256(&plain(LA)));
    let mut tx = Tx::default();
    tx.inputs[0] = inp(PA, 77, plain(LA));
    let body = format!("assert!(jet::eq_64(vault_input_amount(0, {la}), 77));");
    run(VAULT, &body).tx(tx.clone()).accepts();
    tx.inputs[0] = inp(CA, 77, plain(LA));
    run(VAULT, &body).tx(tx.clone()).rejects();
    tx.inputs[0] = inp(PA, 77, plain(FA));
    run(VAULT, &body).tx(tx).rejects();
}

#[test]
fn apply_vault_rules_directly() {
    let body = "apply_vault_rules(1100, 550, 2, 2, 3, 3);";
    let tx = Tx {
        inputs: vec![inp(BN, 1, plain(1)), inp(CA, 1000, plain(2))],
        outputs: vec![out(BN, 1, plain(1)), out(CA, 1, plain(2)), out(PA, 540, plain(LA)), out(PA, 10, plain(FF))],
        ..Default::default()
    };
    run(VAULT, body).tx(tx.clone()).accepts();
    // zero-valued outputs are still required: d=1100,x=0 -> lender 0, protocol 0, d != x -> LA, FA
    let zero = Tx {
        outputs: vec![out(BN, 1, plain(1)), out(CA, 1, plain(2)), out(PA, 0, plain(LA)), out(PA, 0, plain(FA))],
        ..tx.clone()
    };
    run(VAULT, "apply_vault_rules(1100, 0, 2, 2, 3, 3);").tx(zero.clone()).accepts();
    let mut missing = zero;
    missing.outputs.truncate(3);
    run(VAULT, "apply_vault_rules(1100, 0, 2, 2, 3, 3);").tx(missing).rejects();
    // d < x makes the lender amount's T-d fine but x > ... lender_this = x - protocol_this stays checked
    run(VAULT, "apply_vault_rules(1100, 1101, 2, 2, 3, 3);").tx(tx).rejects();
}
