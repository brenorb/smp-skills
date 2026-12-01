//! Fee-ceiling arithmetic tests, run against tests/fee_only.simf (a test-only
//! fragment of the deliverable with the signature/output steps removed).
//! Ceiling = 1000 + (effective_lock_time - 1734967235); accept iff fee0 < ceiling.
mod common;
use common::{evaluate, Tx};

const FRAGMENT: &str = include_str!("fee_only.simf");
const BASE: u32 = 1734967235;

fn run(locktime: u32, fee: Option<u64>, sequence: u32) -> bool {
    evaluate(
        FRAGMENT,
        &[],
        &[],
        Tx { locktime, fee, sequence, ..Tx::default() },
    )
    .is_ok()
}

#[test]
fn at_base_time_ceiling_is_1000() {
    assert!(run(BASE, None, 0xfffffffe), "zero fee at base must pass");
    assert!(run(BASE, Some(999), 0xfffffffe), "fee 999 < 1000 must pass");
    assert!(!run(BASE, Some(1000), 0xfffffffe), "fee 1000 == ceiling must fail");
    assert!(!run(BASE, Some(1001), 0xfffffffe), "fee 1001 > ceiling must fail");
}

#[test]
fn ceiling_grows_with_elapsed_time() {
    assert!(run(BASE + 500, Some(1499), 0xfffffffe));
    assert!(!run(BASE + 500, Some(1500), 0xfffffffe));
}

#[test]
fn lock_time_below_base_borrows_and_rejects() {
    assert!(!run(BASE - 1, None, 0xfffffffe), "borrow must reject");
    assert!(!run(BASE - 1, Some(0), 0xfffffffe), "borrow must reject even with zero fee");
}

#[test]
fn no_effective_time_lock_rejects() {
    // Height-range raw lock time: effective absolute time is zero -> borrow.
    assert!(!run(499_999_999, None, 0xfffffffe));
    // Raw time lock but every input final: effective absolute time is zero.
    assert!(!run(BASE + 10, None, 0xffffffff));
    // Zero lock time.
    assert!(!run(0, None, 0xfffffffe));
}

#[test]
fn large_elapsed_has_no_overflow_and_large_fee_passes() {
    // elapsed = 4294967295 - 1734967235 = 2560000060; ceiling = 2560001060.
    assert!(run(u32::MAX, Some(2_000_000_000), 0xfffffffe));
    assert!(!run(u32::MAX, Some(2_560_001_060), 0xfffffffe));
}
