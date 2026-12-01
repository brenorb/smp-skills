mod common;
use common::{evaluate, Failure, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// The program hard-codes hot key A (@PK1 = G) and cold key B (@PK2 = 2G).
// The positive tests below establish that @SIG1 verifies under A and @SIG2 under B.

fn run(witness: &str, tx: Tx) -> Result<(), Failure> {
    evaluate(SOURCE, &[("SPEND_PATH", witness)], tx)
}

fn hot_tx(sequence: u32) -> Tx {
    Tx {
        sequence,
        ..Tx::default()
    }
}

fn assert_accepted(result: Result<(), Failure>) {
    if let Err(e) = result {
        panic!("expected acceptance, got {e:?}");
    }
}

fn assert_rejected(result: Result<(), Failure>) {
    let e = result.expect_err("expected rejection, but the program accepted");
    assert_eq!(e.stage, "execution", "rejection must be an execution failure: {e:?}");
}

// ---- Hot path: signature by A and aggregate block distance >= 1000 ----

#[test]
fn hot_accepts_distance_exactly_1000() {
    assert_accepted(run("Left((@SIG1, 0))", hot_tx(1000)));
}

#[test]
fn hot_accepts_distance_above_1000() {
    assert_accepted(run("Left((@SIG1, 0))", hot_tx(0xffff)));
}

#[test]
fn hot_rejects_distance_999() {
    assert_rejected(run("Left((@SIG1, 0))", hot_tx(999)));
}

#[test]
fn hot_rejects_zero_distance() {
    assert_rejected(run("Left((@SIG1, 0))", hot_tx(0)));
}

#[test]
fn hot_uses_only_low_16_bits_of_sequence() {
    // Bit 16 set, low 16 bits = 1000: distance 1000 qualifies.
    assert_accepted(run("Left((@SIG1, 0))", hot_tx(0x0001_03e8)));
}

#[test]
fn hot_rejects_version_1_even_with_lock() {
    let tx = Tx { version: 1, ..hot_tx(1000) };
    assert_rejected(run("Left((@SIG1, 0))", tx));
}

#[test]
fn hot_rejects_version_0_even_with_lock() {
    let tx = Tx { version: 0, ..hot_tx(1000) };
    assert_rejected(run("Left((@SIG1, 0))", tx));
}

#[test]
fn hot_accepts_version_3_with_lock() {
    let tx = Tx { version: 3, ..hot_tx(1000) };
    assert_accepted(run("Left((@SIG1, 0))", tx));
}

#[test]
fn hot_rejects_disabled_sequence() {
    // bit31 set disables the relative lock.
    assert_rejected(run("Left((@SIG1, 0))", hot_tx(0x8000_03e8)));
}

#[test]
fn hot_rejects_final_sequence() {
    assert_rejected(run("Left((@SIG1, 0))", hot_tx(0xffff_ffff)));
}

#[test]
fn hot_rejects_time_based_sequence() {
    // bit22 set selects 512-second units, not blocks.
    assert_rejected(run("Left((@SIG1, 0))", hot_tx(0x0040_03e8)));
}

#[test]
fn hot_accepts_qualifying_other_input_via_index() {
    // Current input distance 0; input 1 has distance 1000. Aggregate max = 1000.
    let tx = Tx { other_sequence: Some(1000), ..hot_tx(0) };
    assert_accepted(run("Left((@SIG1, 1))", tx));
}

#[test]
fn hot_rejects_current_input_when_only_other_input_qualifies() {
    // Index 0 names the current input, whose distance is 0, so it cannot prove >= 1000.
    let tx = Tx { other_sequence: Some(1000), ..hot_tx(0) };
    assert_rejected(run("Left((@SIG1, 0))", tx));
}

#[test]
fn hot_ignores_disabled_other_input_with_large_distance() {
    // Input 1 has a huge distance but is disabled; only input 0 qualifies.
    let tx = Tx { other_sequence: Some(0x8000_1388), ..hot_tx(1000) };
    assert_accepted(run("Left((@SIG1, 0))", tx));
    assert_rejected(run("Left((@SIG1, 1))", tx));
}

#[test]
fn hot_ignores_time_based_other_input_with_large_distance() {
    let tx = Tx { other_sequence: Some(0x0040_1388), ..hot_tx(0) };
    assert_rejected(run("Left((@SIG1, 1))", tx));
}

#[test]
fn hot_rejects_index_out_of_range() {
    assert_rejected(run("Left((@SIG1, 1))", hot_tx(1000)));
}

#[test]
fn hot_rejects_invalid_signature() {
    assert_rejected(run("Left((@INVALID, 0))", hot_tx(1000)));
}

#[test]
fn hot_rejects_cold_key_signature_in_hot_branch() {
    assert_rejected(run("Left((@SIG2, 0))", hot_tx(1000)));
}

#[test]
fn hot_rejects_altered_transaction() {
    let tx = Tx { mutate_output_after_signing: true, ..hot_tx(1000) };
    assert_rejected(run("Left((@SIG1, 0))", tx));
}

// ---- Cold path: signature by B, no time check ----

#[test]
fn cold_accepts_final_sequence_without_time_check() {
    assert_accepted(run("Right(@SIG2)", Tx { sequence: 0xffff_ffff, ..Tx::default() }));
}

#[test]
fn cold_accepts_version_1_with_zero_lock() {
    let tx = Tx { version: 1, sequence: 0, ..Tx::default() };
    assert_accepted(run("Right(@SIG2)", tx));
}

#[test]
fn cold_accepts_small_distance_and_any_locktime() {
    let tx = Tx { locktime: 500_000_001, sequence: 1, ..Tx::default() };
    assert_accepted(run("Right(@SIG2)", tx));
}

#[test]
fn cold_rejects_invalid_signature() {
    assert_rejected(run("Right(@INVALID)", Tx::default()));
}

#[test]
fn cold_rejects_hot_key_signature() {
    assert_rejected(run("Right(@SIG1)", Tx::default()));
}

#[test]
fn cold_rejects_altered_transaction() {
    let tx = Tx { mutate_output_after_signing: true, ..Tx::default() };
    assert_rejected(run("Right(@SIG2)", tx));
}
