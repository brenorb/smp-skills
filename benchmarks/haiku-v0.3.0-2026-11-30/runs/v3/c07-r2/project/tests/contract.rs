mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Hot key A = test secret 1 (@PK1 / @SIG1). Cold key B = test secret 2 (@PK2 / @SIG2).
// Witness SPEND: Left(hot signature) or Right(cold signature).

const TIME_FLAG: u32 = 1 << 22;
const DISABLE_FLAG: u32 = 1 << 31;

fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("SPEND", "Left(@SIG1)")
}

fn hot_spend<'a>() -> Spend<'a> {
    spend()
}

fn cold_spend<'a>() -> Spend<'a> {
    spend().witness("SPEND", "Right(@SIG2)")
}

// Version-2 transaction whose executing input (index 0) has the given sequence.
fn v2(sequence: u32) -> Tx {
    Tx { version: 2, ..Tx::sequence(sequence) }
}

// ---------- Hot path: key A + aggregate block distance >= 1000 ----------

#[test]
fn hot_accepts_at_distance_1000() {
    hot_spend().tx(v2(1000)).accepts();
}

#[test]
fn hot_accepts_above_distance_1000() {
    hot_spend().tx(v2(1001)).accepts();
    hot_spend().tx(v2(0xffff)).accepts();
    hot_spend().tx(v2(2000)).accepts();
}

#[test]
fn hot_accepts_when_another_input_meets_distance() {
    // Aggregate semantics (C05): the executing input has sequence 0, but another
    // input with block distance 1000 satisfies the aggregate check.
    let tx = Tx {
        version: 2,
        inputs: vec![Input::default(), Input { sequence: 1000, ..Default::default() }],
        ..Tx::sequence(0)
    };
    hot_spend().tx(tx).accepts();
}

#[test]
fn hot_rejects_distance_999() {
    hot_spend().tx(v2(999)).rejects();
    hot_spend().tx(v2(0)).rejects();
}

#[test]
fn hot_rejects_final_sequence() {
    hot_spend().tx(v2(0xffff_ffff)).rejects();
}

#[test]
fn hot_rejects_disabled_bit_with_distance() {
    hot_spend().tx(v2(DISABLE_FLAG | 1000)).rejects();
}

#[test]
fn hot_rejects_time_based_sequence() {
    // bit22 set: the low 16 bits are a time duration, not a block distance.
    hot_spend().tx(v2(TIME_FLAG | 1000)).rejects();
}

#[test]
fn hot_rejects_version_1() {
    let tx = Tx { version: 1, ..Tx::sequence(1000) };
    hot_spend().tx(tx).rejects();
}

#[test]
fn hot_rejects_when_other_inputs_below_distance() {
    let tx = Tx {
        version: 2,
        inputs: vec![Input::default(), Input { sequence: 999, ..Default::default() }],
        ..Tx::sequence(0)
    };
    hot_spend().tx(tx).rejects();
}

#[test]
fn hot_rejects_invalid_signature() {
    hot_spend().witness("SPEND", "Left(@INVALID)").tx(v2(1000)).rejects();
}

#[test]
fn hot_branch_rejects_key_b() {
    hot_spend().witness("SPEND", "Left(@SIG2)").tx(v2(1000)).rejects();
}

// ---------- Cold path: key B, no time check ----------

#[test]
fn cold_accepts_default_transaction() {
    cold_spend().accepts();
}

#[test]
fn cold_accepts_without_any_time_check() {
    cold_spend().tx(Tx::sequence(0)).accepts();
    cold_spend().tx(Tx { version: 1, ..Tx::sequence(0) }).accepts();
    cold_spend().tx(Tx { version: 2, ..Tx::sequence(0xffff_ffff) }).accepts();
    cold_spend().tx(Tx { locktime: 5, ..Tx::sequence(0) }).accepts();
    cold_spend().tx(Tx { locktime: 600_000_000, ..Tx::sequence(0) }).accepts();
    cold_spend().tx(Tx { version: 2, ..Tx::sequence(1) }).accepts();
}

#[test]
fn cold_rejects_key_a() {
    cold_spend().witness("SPEND", "Right(@SIG1)").rejects();
}

#[test]
fn cold_rejects_invalid_signature() {
    cold_spend().witness("SPEND", "Right(@INVALID)").rejects();
}

// ---------- Signature commitments ----------

#[test]
fn hot_signature_covers_outputs() {
    let changed = Tx {
        version: 2,
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Tx::sequence(1000)
    };
    hot_spend().signed_tx(v2(1000)).tx(changed).rejects();
}

#[test]
fn cold_signature_covers_outputs() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Tx::default()
    };
    cold_spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn hot_signature_covers_sequence() {
    // Signed at sequence 1000; executing at 2000 would pass the distance check,
    // so rejection here comes from the signature commitment.
    hot_spend().signed_tx(v2(1000)).tx(v2(2000)).rejects();
}

#[test]
fn hot_signature_covers_version() {
    // Signed at version 2; executing at version 3 would pass the distance check.
    let v3 = Tx { version: 3, ..Tx::sequence(1000) };
    hot_spend().signed_tx(v2(1000)).tx(v3).rejects();
}

#[test]
fn cold_signature_covers_locktime() {
    cold_spend().signed_tx(Tx::sequence(0)).tx(Tx { locktime: 5, ..Tx::sequence(0) }).rejects();
}
