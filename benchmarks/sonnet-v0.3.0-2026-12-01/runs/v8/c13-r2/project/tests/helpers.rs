mod common;
use common::Spend;

#[test]
fn fee_ceiling_values() {
    let src = "use crate::lib::fee::fee_ceiling; fn main() {
        assert!(jet::eq_64(fee_ceiling(1734967235), 1000));
        assert!(jet::eq_64(fee_ceiling(1734967236), 1001));
        assert!(jet::eq_64(fee_ceiling(4294967295), 2560001060));
    }";
    Spend::new(src).accepts();
}

#[test]
fn fee_ceiling_rejects_borrow() {
    Spend::new("use crate::lib::fee::fee_ceiling; fn main() { let _: u64 = fee_ceiling(1734967234); }").rejects();
    Spend::new("use crate::lib::fee::fee_ceiling; fn main() { let _: u64 = fee_ceiling(0); }").rejects();
}

#[test]
fn check_fee_bounds() {
    // default tx: no zero-asset fee, so total fee = 0 < 1000
    Spend::new("use crate::lib::fee::check_fee; fn main() { check_fee(1734967235); }").accepts();
    Spend::new("use crate::lib::fee::lbtc_fee; fn main() { assert!(jet::eq_64(lbtc_fee(), 0)); }").accepts();
}

#[test]
fn digest_helpers_run() {
    Spend::new("use crate::lib::digest::{tx_digest, signed_message}; fn main() { assert!(jet::eq_256(tx_digest(), tx_digest())); let _: u256 = signed_message(); }").accepts();
}
