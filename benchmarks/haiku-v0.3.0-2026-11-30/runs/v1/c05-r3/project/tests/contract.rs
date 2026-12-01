mod common;
use common::{evaluate, Failure, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Sample fixed keys: A (sender), B (recipient), C (escrow).
// Fixture keys @PK1, @PK2, @PK3 are secrets 1, 2, 3, whose x-only keys are A, B, C.
const A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const C: &str = "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9";

fn params() -> [(&'static str, &'static str); 3] {
    [("SENDER", A), ("RECIPIENT", B), ("ESCROW", C)]
}

fn run(witness: &str, tx: Tx) -> Result<(), Failure> {
    evaluate(SOURCE, &params(), &[("PATH", witness)], tx)
}

fn assert_accepts(witness: &str, tx: Tx) {
    let result = run(witness, tx);
    assert!(result.is_ok(), "expected acceptance for {witness}: {result:?}");
}

fn assert_rejects(witness: &str, tx: Tx) {
    let error = run(witness, tx).unwrap_err();
    assert_eq!(error.stage, "execution", "expected execution rejection for {witness}: {error:?}");
}

// Transaction with a block-based relative distance of 0 on the current input.
fn zero_distance() -> Tx {
    Tx { sequence: 0, ..Tx::default() }
}

// ---------- Cooperation: exactly two valid present signatures ----------

#[test]
fn coop_accepts_each_exact_pair() {
    assert_accepts("Left((Some(@SIG1), Some(@SIG2), None))", Tx::default());
    assert_accepts("Left((Some(@SIG1), None, Some(@SIG3)))", Tx::default());
    assert_accepts("Left((None, Some(@SIG2), Some(@SIG3)))", Tx::default());
}

#[test]
fn coop_accepts_without_time_restriction() {
    // Final sequence, version 1, zero locktime: cooperation has no timelock.
    let tx = Tx { sequence: 0xffffffff, version: 1, ..Tx::default() };
    assert_accepts("Left((Some(@SIG1), None, Some(@SIG3)))", tx);
    assert_accepts("Left((None, Some(@SIG2), Some(@SIG3)))", zero_distance());
}

#[test]
fn coop_rejects_three_signatures() {
    assert_rejects("Left((Some(@SIG1), Some(@SIG2), Some(@SIG3)))", Tx::default());
}

#[test]
fn coop_rejects_one_signature() {
    assert_rejects("Left((Some(@SIG1), None, None))", Tx::default());
    assert_rejects("Left((None, Some(@SIG2), None))", Tx::default());
    assert_rejects("Left((None, None, Some(@SIG3)))", Tx::default());
}

#[test]
fn coop_rejects_zero_signatures() {
    assert_rejects("Left((None, None, None))", Tx::default());
}

#[test]
fn coop_rejects_invalid_extra_signature() {
    // Two valid signatures plus an invalid present third: must reject.
    assert_rejects("Left((Some(@SIG1), Some(@SIG2), Some(@INVALID)))", Tx::default());
}

#[test]
fn coop_rejects_invalid_in_counted_pair() {
    assert_rejects("Left((Some(@INVALID), Some(@SIG2), None))", Tx::default());
    assert_rejects("Left((Some(@SIG1), Some(@INVALID), None))", Tx::default());
    assert_rejects("Left((None, Some(@INVALID), Some(@SIG3)))", Tx::default());
}

#[test]
fn coop_rejects_signature_in_wrong_slot() {
    // Slot A expects A's key; SIG2 is B's signature.
    assert_rejects("Left((Some(@SIG2), Some(@SIG1), None))", Tx::default());
    assert_rejects("Left((Some(@SIG1), None, Some(@SIG1)))", Tx::default());
}

#[test]
fn coop_rejects_escrow_key_alone() {
    assert_rejects("Left((None, None, Some(@SIG3)))", Tx::default());
}

#[test]
fn coop_rejects_altered_transaction() {
    let tx = Tx { mutate_output_after_signing: true, ..Tx::default() };
    assert_rejects("Left((Some(@SIG1), Some(@SIG2), None))", tx);
}

// ---------- Recovery: sender signature plus aggregate distance >= 1000 ----------

#[test]
fn recovery_accepts_sender_with_distance_on_current_input() {
    assert_accepts("Right(@SIG1)", Tx { sequence: 1000, version: 2, ..Tx::default() });
}

#[test]
fn recovery_accepts_distance_from_other_input() {
    // Current input has distance 0; another input carries 1000.
    let tx = Tx { sequence: 0, version: 2, other_sequence: Some(1000), ..Tx::default() };
    assert_accepts("Right(@SIG1)", tx);
}

#[test]
fn recovery_threshold_boundary() {
    assert_accepts("Right(@SIG1)", Tx { sequence: 1001, version: 2, ..Tx::default() });
    assert_rejects("Right(@SIG1)", Tx { sequence: 999, version: 2, ..Tx::default() });
}

#[test]
fn recovery_rejects_distance_below_threshold() {
    assert_rejects("Right(@SIG1)", Tx { sequence: 1, version: 2, ..Tx::default() });
    assert_rejects("Right(@SIG1)", Tx { sequence: 0, version: 2, ..Tx::default() });
}

#[test]
fn recovery_rejects_old_transaction_version() {
    assert_rejects("Right(@SIG1)", Tx { sequence: 5000, version: 1, ..Tx::default() });
}

#[test]
fn recovery_rejects_time_based_and_disabled_sequences() {
    // Time-based (bit22) sequences do not count, even with low bits >= 1000.
    let time_based = (1u32 << 22) | 5000;
    assert_rejects("Right(@SIG1)", Tx { sequence: time_based, version: 2, ..Tx::default() });
    // Disabled (bit31) sequences do not count.
    let disabled = (1u32 << 31) | 5000;
    assert_rejects("Right(@SIG1)", Tx { sequence: disabled, version: 2, ..Tx::default() });
    // Final sequence does not count.
    assert_rejects("Right(@SIG1)", Tx { sequence: 0xffffffff, version: 2, ..Tx::default() });
}

#[test]
fn recovery_ignores_non_qualifying_other_input() {
    // Other input is time-based with value 2000: it does not qualify.
    let other = (1u32 << 22) | 2000;
    let tx = Tx { sequence: 0, version: 2, other_sequence: Some(other), ..Tx::default() };
    assert_rejects("Right(@SIG1)", tx);
}

#[test]
fn recovery_rejects_non_sender_signature() {
    assert_rejects("Right(@SIG2)", Tx { sequence: 1000, version: 2, ..Tx::default() });
    assert_rejects("Right(@SIG3)", Tx { sequence: 1000, version: 2, ..Tx::default() });
}

#[test]
fn recovery_rejects_invalid_signature() {
    assert_rejects("Right(@INVALID)", Tx { sequence: 1000, version: 2, ..Tx::default() });
}

#[test]
fn recovery_rejects_altered_transaction() {
    let tx = Tx { sequence: 1000, version: 2, mutate_output_after_signing: true, ..Tx::default() };
    assert_rejects("Right(@SIG1)", tx);
}
