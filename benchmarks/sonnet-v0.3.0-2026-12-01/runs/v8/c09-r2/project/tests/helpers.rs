mod common;
use common::{Spend, Tx};

#[test]
fn check_sig_helper() {
    let src = "use crate::lib::auth::check_sig; fn main() { check_sig(0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798, witness::S) }";
    Spend::new(src).witness("S", "@SIG1").accepts();
    Spend::new(src).witness("S", "@SIG2").rejects();
    Spend::new(src).witness("S", "@INVALID").rejects();
}

#[test]
fn sequence_ok_helper() {
    let src = "use crate::lib::sequence::sequence_ok; fn main() { sequence_ok(witness::SEQ, 25920) }";
    let ok = |n: u32| Spend::new(src).witness("SEQ", &n.to_string());
    ok(25920).accepts();
    ok(65535).accepts();
    ok(0x00010000 | 25920).accepts();
    ok(25919).rejects();
    ok(0x80000000 | 25920).rejects();
    ok(0x00400000 | 25920).rejects();
    let _ = Tx::default();
}
