mod common;
use common::{Output, Spend, Tx};

#[test]
fn key_literals() {
    Spend::new(
        "use crate::lib::auth::{key_a, key_b, key_c};
         fn main() {
            assert!(jet::eq_256(key_a(), 0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798));
            assert!(jet::eq_256(key_b(), 0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5));
            assert!(jet::eq_256(key_c(), 0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9));
         }",
    )
    .accepts();
}

#[test]
fn check_sig_helper() {
    let src = "use crate::lib::auth::check_sig; fn main() { check_sig(param::K, witness::S) }";
    Spend::new(src).param("K", "@PK4").witness("S", "@SIG4").accepts();
    Spend::new(src).param("K", "@PK4").witness("S", "@SIG5").rejects();
    Spend::new(src).param("K", "@PK4").witness("S", "@INVALID").rejects();
}

#[test]
fn delay_helper() {
    let src = "use crate::lib::delay::require_own_block_delay; fn main() { require_own_block_delay(10); }";
    Spend::new(src).tx(Tx::sequence(10)).accepts();
    Spend::new(src).tx(Tx::sequence(9)).rejects();
    Spend::new(src).tx(Tx::sequence(0x0040_000a)).rejects();
    Spend::new(src).tx(Tx::sequence(0x8000_000a)).rejects();
    Spend::new(src).tx(Tx { version: 1, ..Tx::sequence(10) }).rejects();
}

#[test]
fn refresh_shape_helper() {
    let src = "use crate::lib::refresh_outputs::require_refresh_shape; fn main() { require_refresh_shape(); }";
    let good = Tx {
        outputs: vec![Output { script: vec![0x51], ..Default::default() }, Output::fee(1)],
        ..Default::default()
    };
    Spend::new(src).tx(good).accepts();
    Spend::new(src).rejects(); // default outputs: script differs, no fee at index 1
    let bad_script = Tx { outputs: vec![Output::default(), Output::fee(1)], ..Default::default() };
    Spend::new(src).tx(bad_script).rejects();
    let extra = Tx {
        outputs: vec![Output { script: vec![0x51], ..Default::default() }, Output::fee(1), Output::fee(1)],
        ..Default::default()
    };
    Spend::new(src).tx(extra).rejects();
}
