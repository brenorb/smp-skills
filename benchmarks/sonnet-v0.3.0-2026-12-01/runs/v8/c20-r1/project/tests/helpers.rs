mod common;
use common::{Input, Output, Spend, Tx};

fn t(body: &str) -> Spend<'static> {
    let src = format!(
        "use crate::lib::math::{{premium_for, sub_no_borrow, assert_div_exact}}; \
         use crate::lib::common::{{assert_current_index_0, assert_current_index_0_or_1, assert_inputs_share_script, check_user_sig}}; \
         fn main() {{ {body} }}"
    );
    Spend::new(Box::leak(src.into_boxed_str())).param("USER_PUBKEY", "@PK1")
}
fn at(index: usize, n: usize) -> Tx {
    Tx { inputs: (0..n).map(|i| Input { txid: [i as u8; 32], ..Default::default() }).collect(), index, ..Default::default() }
}

#[test]
fn premium_for_cases() {
    t("assert!(jet::eq_64(premium_for(5, 3), 15));").accepts();
    t("assert!(jet::eq_64(premium_for(0, 18446744073709551615), 0));").accepts();
    t("let _: u64 = premium_for(4294967296, 4294967296);").rejects();
    t("let _: u64 = premium_for(18446744073709551615, 2);").rejects();
    t("assert!(jet::eq_64(premium_for(9, 2), 19));").rejects();
}

#[test]
fn sub_cases() {
    t("assert!(jet::eq_64(sub_no_borrow(5, 5), 0));").accepts();
    t("assert!(jet::eq_64(sub_no_borrow(9, 4), 5));").accepts();
    t("let _: u64 = sub_no_borrow(4, 5);").rejects();
}

#[test]
fn div_cases() {
    t("assert_div_exact(400, 10, 40);").accepts();
    t("assert_div_exact(0, 0, 0);").accepts();
    t("assert_div_exact(401, 10, 40);").rejects();
    t("assert_div_exact(400, 10, 39);").rejects();
    t("assert_div_exact(1, 0, 0);").rejects();
}

#[test]
fn index_cases() {
    t("assert_current_index_0();").tx(at(0, 2)).accepts();
    t("assert_current_index_0();").tx(at(1, 2)).rejects();
    t("assert_current_index_0_or_1();").tx(at(0, 3)).accepts();
    t("assert_current_index_0_or_1();").tx(at(1, 3)).accepts();
    t("assert_current_index_0_or_1();").tx(at(2, 3)).rejects();
}

#[test]
fn shared_script_cases() {
    t("assert_inputs_share_script();").tx(at(0, 2)).accepts();
    let mut x = at(0, 2);
    x.inputs[1].script = vec![0x53];
    t("assert_inputs_share_script();").tx(x).rejects();
    t("assert_inputs_share_script();").tx(at(0, 1)).rejects();
}

#[test]
fn sig_cases() {
    let _ = Output::default();
    let s = |w: &str| t("let s: Signature = witness::S; check_user_sig(s);").witness("S", w);
    // helper uses param::USER_PUBKEY
    s("@SIG1").param("USER_PUBKEY", "@PK1").accepts();
    s("@SIG2").param("USER_PUBKEY", "@PK1").rejects();
    s("@INVALID").param("USER_PUBKEY", "@PK1").rejects();
}
