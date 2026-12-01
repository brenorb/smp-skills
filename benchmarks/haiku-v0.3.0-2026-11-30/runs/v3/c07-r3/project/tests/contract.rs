mod common;
use common::{Input, Spend, Tx};

// Key indices of the fixture: @SIG1 is signed by A, @SIG2 by B, @SIG3 by C.
// Hot branch: Left(sig). Cold branch: Right(sig).
const SOURCE: &str = include_str!("../simf/contract.simf");

const HOT: &str = "Left(@SIG1)";
const COLD: &str = "Right(@SIG2)";

fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
}

/// Single input with the given sequence, version 2 (default).
fn seq(sequence: u32) -> Tx {
    Tx::sequence(sequence)
}

/// Single input with the given sequence and transaction version.
fn seq_v(version: u32, sequence: u32) -> Tx {
    Tx { version, ..Tx::sequence(sequence) }
}

/// Two inputs; the executing input is index 0.
fn two_inputs(own: u32, other: u32) -> Tx {
    Tx {
        inputs: vec![
            Input { sequence: own, ..Default::default() },
            Input { sequence: other, txid: [9; 32], ..Default::default() },
        ],
        ..Default::default()
    }
}

// ---------- Hot branch: accepts ----------

#[test]
fn hot_accepts_at_exact_threshold() {
    spend().witness("SPEND", HOT).tx(seq(1000)).accepts();
}

#[test]
fn hot_accepts_above_threshold() {
    spend().witness("SPEND", HOT).tx(seq(1001)).accepts();
    spend().witness("SPEND", HOT).tx(seq(65535)).accepts();
}

#[test]
fn hot_rejects_default_nonfinal_sequence() {
    // 0xfffffffe is non-final but has bit 31 set (relative lock disabled): distance 0.
    spend().witness("SPEND", HOT).rejects();
}

#[test]
fn hot_accepts_when_another_input_meets_distance() {
    // Executing input has distance 0; another input has 1000, so the aggregate is 1000.
    spend().witness("SPEND", HOT).tx(two_inputs(0, 1000)).accepts();
}

#[test]
fn hot_aggregate_uses_maximum_over_inputs() {
    // Max of 500 and 1200 is 1200 >= 1000.
    spend().witness("SPEND", HOT).tx(two_inputs(500, 1200)).accepts();
}

#[test]
fn hot_accepts_when_distance_bits_above_16_are_set() {
    // Only the low 16 bits count: 0x00010000 | 1000 has distance 1000.
    spend().witness("SPEND", HOT).tx(seq(0x0001_03e8)).accepts();
}

#[test]
fn hot_accepts_with_unrelated_outputs_and_locktime() {
    // Fields the request does not restrict must not affect acceptance.
    let tx = Tx { locktime: 123, outputs: vec![common::Output::default()], ..seq(1000) };
    spend().witness("SPEND", HOT).tx(tx).accepts();
}

// ---------- Hot branch: rejects ----------

#[test]
fn hot_rejects_below_threshold() {
    spend().witness("SPEND", HOT).tx(seq(999)).rejects();
    spend().witness("SPEND", HOT).tx(seq(0)).rejects();
}

#[test]
fn hot_rejects_old_transaction_version() {
    // Aggregate distance is zero for version below 2.
    spend().witness("SPEND", HOT).tx(seq_v(1, 1000)).rejects();
    spend().witness("SPEND", HOT).tx(seq_v(1, 65535)).rejects();
}

#[test]
fn hot_rejects_disabled_sequence_bit() {
    // Bit 31 set: the input carries no relative lock.
    spend().witness("SPEND", HOT).tx(seq(0x8000_03e8)).rejects();
}

#[test]
fn hot_rejects_time_based_sequence_bit() {
    // Bit 22 set: time-based lock, does not count as a block distance.
    spend().witness("SPEND", HOT).tx(seq(0x0040_03e8)).rejects();
}

#[test]
fn hot_rejects_when_only_disabled_or_time_inputs_are_large() {
    // The other input is disabled/time-based and must not contribute.
    spend().witness("SPEND", HOT).tx(two_inputs(0, 0x8000_ffff)).rejects();
    spend().witness("SPEND", HOT).tx(two_inputs(0, 0x0040_ffff)).rejects();
}

#[test]
fn hot_rejects_when_all_inputs_below_threshold() {
    // Max of 500 and 900 is 900 < 1000.
    spend().witness("SPEND", HOT).tx(two_inputs(500, 900)).rejects();
}

#[test]
fn hot_rejects_cold_key_signature() {
    spend().witness("SPEND", "Left(@SIG2)").tx(seq(1000)).rejects();
}

#[test]
fn hot_rejects_third_key_signature() {
    spend().witness("SPEND", "Left(@SIG3)").tx(seq(1000)).rejects();
}

#[test]
fn hot_rejects_invalid_signature() {
    spend().witness("SPEND", "Left(@INVALID)").tx(seq(1000)).rejects();
}

#[test]
fn hot_signature_covers_outputs() {
    let changed = Tx { outputs: vec![common::Output { amount: 1, ..Default::default() }, common::Output::fee(98_999)], ..seq(1000) };
    spend().witness("SPEND", HOT).signed_tx(seq(1000)).tx(changed).rejects();
}

#[test]
fn hot_signature_covers_every_input() {
    // Extra input (not executing) changes sig_all_hash: signature for the base tx must fail.
    let more = two_inputs(1000, 1000);
    spend().witness("SPEND", HOT).signed_tx(seq(1000)).tx(more.clone()).rejects();
    spend().witness("SPEND", HOT).tx(more).accepts();
}

// ---------- Cold branch: accepts (no time check) ----------

#[test]
fn cold_accepts_default_transaction() {
    spend().witness("SPEND", COLD).accepts();
}

#[test]
fn cold_accepts_with_zero_distance() {
    spend().witness("SPEND", COLD).tx(seq(0)).accepts();
    spend().witness("SPEND", COLD).tx(seq(999)).accepts();
}

#[test]
fn cold_accepts_old_version_and_disabled_sequence() {
    spend().witness("SPEND", COLD).tx(seq_v(1, 0x8000_0000)).accepts();
    spend().witness("SPEND", COLD).tx(seq_v(1, 0)).accepts();
}

#[test]
fn cold_accepts_with_locktime_and_final_sequence() {
    let tx = Tx { locktime: 500_000, ..Tx::sequence(0xffff_ffff) };
    spend().witness("SPEND", COLD).tx(tx).accepts();
}

// ---------- Cold branch: rejects ----------

#[test]
fn cold_rejects_hot_key_signature() {
    spend().witness("SPEND", "Right(@SIG1)").rejects();
}

#[test]
fn cold_rejects_third_key_signature() {
    spend().witness("SPEND", "Right(@SIG3)").rejects();
}

#[test]
fn cold_rejects_invalid_signature() {
    spend().witness("SPEND", "Right(@INVALID)").rejects();
}

#[test]
fn cold_signature_covers_outputs() {
    let changed = Tx { outputs: vec![common::Output { amount: 1, ..Default::default() }, common::Output::fee(98_999)], ..Default::default() };
    spend().witness("SPEND", COLD).signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn cold_signature_covers_every_input() {
    let more = two_inputs(0xffff_fffe, 0xffff_fffe);
    spend().witness("SPEND", COLD).signed_tx(Tx::default()).tx(more.clone()).rejects();
    spend().witness("SPEND", COLD).tx(more).accepts();
}

// ---------- Branch selection ----------

#[test]
fn hot_key_cannot_use_cold_branch_and_vice_versa() {
    spend().witness("SPEND", "Left(@SIG2)").rejects();
    spend().witness("SPEND", "Right(@SIG1)").rejects();
}
