mod common;
use common::Spend;

fn run(body: &str) -> Spend<'static> {
    // helper wrapped in a main so it can be executed directly
    let src = format!(
        "use crate::lib::auth::{{count_sig, count_all, sender, recipient, escrow}}; \
         use std::lib::asserts::assert_eq_8; fn main() {{ {body} }}"
    );
    Spend::new(Box::leak(src.into_boxed_str()))
}

#[test]
fn key_constants() {
    run("assert!(jet::eq_256(sender(), 0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798)); \
         assert!(jet::eq_256(recipient(), 0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5)); \
         assert!(jet::eq_256(escrow(), 0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9));")
        .accepts();
}

#[test]
fn count_sig_behaviour() {
    run("assert_eq_8(count_sig(sender(), None), 0);").accepts();
    run("assert_eq_8(count_sig(sender(), Some(witness::S)), 1);").witness("S", "@SIG1").accepts();
    run("assert_eq_8(count_sig(sender(), Some(witness::S)), 1);").witness("S", "@SIG2").rejects();
    run("assert_eq_8(count_sig(sender(), Some(witness::S)), 1);").witness("S", "@INVALID").rejects();
}

#[test]
fn count_all_counts_and_verifies() {
    let body = "assert_eq_8(count_all(Some(witness::S1), None, Some(witness::S3)), 2);";
    run(body).witness("S1", "@SIG1").witness("S3", "@SIG3").accepts();
    run(body).witness("S1", "@SIG1").witness("S3", "@INVALID").rejects();
    run("assert_eq_8(count_all(None, None, None), 0);").accepts();
}
