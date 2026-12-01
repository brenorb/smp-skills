mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Fixed keys: A = secret 1 (generator), B = secret 2 (2G).
const HOT: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const COLD: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

const SEQ_DISABLED_BIT: u32 = 1 << 31;
const SEQ_TIME_BIT: u32 = 1 << 22;
const FINAL: u32 = 0xffff_ffff;

fn vault<'a>() -> Spend<'a> {
    Spend::new(SOURCE).param("HOT", HOT).param("COLD", COLD)
}

// Hot spend: signature by A (@SIG1) on the Left branch.
fn hot<'a>() -> Spend<'a> {
    vault().witness("SPEND", "Left(@SIG1)")
}

// Cold spend: signature by B (@SIG2) on the Right branch.
fn cold<'a>() -> Spend<'a> {
    vault().witness("SPEND", "Right(@SIG2)")
}

// Version-2 transaction whose executing input (index 0) has the given sequence.
fn tx_with(version: u32, sequence: u32) -> Tx {
    Tx { version, ..Tx::sequence(sequence) }
}

fn two_inputs(first: u32, second: u32) -> Tx {
    Tx {
        version: 2,
        index: 0,
        inputs: vec![
            Input { sequence: first, ..Default::default() },
            Input { sequence: second, txid: [9; 32], ..Default::default() },
        ],
        ..Default::default()
    }
}

// ---------- Hot path: signature by A and aggregate distance >= 1000 ----------

#[test]
fn hot_accepts_at_exact_boundary() {
    hot().tx(tx_with(2, 1000)).accepts();
}

#[test]
fn hot_accepts_above_boundary() {
    hot().tx(tx_with(2, 1001)).accepts();
    hot().tx(tx_with(2, 65535)).accepts();
}

#[test]
fn hot_rejects_below_boundary() {
    hot().tx(tx_with(2, 999)).rejects();
    hot().tx(tx_with(2, 1)).rejects();
    hot().tx(tx_with(2, 0)).rejects();
}

#[test]
fn hot_rejects_final_sequence() {
    hot().tx(tx_with(2, FINAL)).rejects();
}

#[test]
fn hot_rejects_old_transaction_version() {
    // Aggregate distance is zero for version < 2.
    hot().tx(tx_with(1, 1000)).rejects();
    hot().tx(tx_with(0, 1000)).rejects();
}

#[test]
fn hot_rejects_disabled_sequence_with_distance_bits() {
    hot().tx(tx_with(2, SEQ_DISABLED_BIT | 1000)).rejects();
}

#[test]
fn hot_rejects_time_based_sequence_with_distance_bits() {
    // Bit 22 set: the value is a time lock, not a block distance.
    hot().tx(tx_with(2, SEQ_TIME_BIT | 1000)).rejects();
    hot().tx(tx_with(2, SEQ_TIME_BIT | 65535)).rejects();
}

#[test]
fn hot_aggregate_accepts_when_another_input_qualifies() {
    // C05 aggregate behavior: the executing input has distance 0, another input has 1000.
    hot().tx(two_inputs(0, 1000)).accepts();
    hot().tx(two_inputs(FINAL, 1500)).accepts();
    hot().tx(two_inputs(1000, 0)).accepts();
}

#[test]
fn hot_aggregate_rejects_when_no_input_qualifies() {
    hot().tx(two_inputs(0, 999)).rejects();
    hot().tx(two_inputs(0, SEQ_TIME_BIT | 1000)).rejects();
    hot().tx(two_inputs(SEQ_DISABLED_BIT | 1000, FINAL)).rejects();
}

#[test]
fn hot_rejects_wrong_signer() {
    hot().witness("SPEND", "Left(@SIG2)").tx(tx_with(2, 1000)).rejects();
}

#[test]
fn hot_rejects_invalid_signature() {
    hot().witness("SPEND", "Left(@INVALID)").tx(tx_with(2, 1000)).rejects();
}

#[test]
fn hot_signature_covers_sequence() {
    // Signed with distance 1000, executed with 999: the sighash differs.
    hot().signed_tx(tx_with(2, 1000)).tx(tx_with(2, 999)).rejects();
}

#[test]
fn hot_signature_covers_version() {
    hot().signed_tx(tx_with(2, 1000)).tx(tx_with(3, 1000)).rejects();
}

#[test]
fn hot_signature_covers_outputs() {
    let changed = Tx {
        version: 2,
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..tx_with(2, 1000)
    };
    hot().signed_tx(tx_with(2, 1000)).tx(changed).rejects();
}

#[test]
fn hot_accepts_when_signed_transaction_has_extra_output() {
    // No output restriction is requested: an arbitrary signed transaction is accepted.
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..tx_with(2, 1000)
    };
    hot().signed_tx(changed.clone()).tx(changed).accepts();
}

#[test]
fn hot_accepts_with_nonzero_locktime() {
    let locked = Tx { locktime: 5, ..tx_with(2, 1000) };
    hot().signed_tx(locked.clone()).tx(locked).accepts();
}

// ---------- Cold path: signature by B, no time check ----------

#[test]
fn cold_accepts_final_sequence() {
    cold().tx(tx_with(2, FINAL)).accepts();
    cold().tx(tx_with(1, FINAL)).accepts();
}

#[test]
fn cold_accepts_without_any_delay() {
    cold().tx(tx_with(2, 0)).accepts();
    cold().tx(tx_with(2, 1)).accepts();
    cold().tx(tx_with(1, 0)).accepts();
}

#[test]
fn cold_accepts_with_time_or_disabled_sequence() {
    cold().tx(tx_with(2, SEQ_TIME_BIT | 1000)).accepts();
    cold().tx(tx_with(2, SEQ_DISABLED_BIT | 1000)).accepts();
}

#[test]
fn cold_accepts_with_nonzero_locktime() {
    let locked = Tx { locktime: 5, ..tx_with(2, 0) };
    cold().signed_tx(locked.clone()).tx(locked).accepts();
}

#[test]
fn cold_rejects_hot_key() {
    cold().witness("SPEND", "Right(@SIG1)").tx(tx_with(2, 1000)).rejects();
}

#[test]
fn cold_rejects_invalid_signature() {
    cold().witness("SPEND", "Right(@INVALID)").tx(tx_with(2, 1000)).rejects();
}

#[test]
fn cold_signature_covers_outputs() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    cold().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn cold_signature_covers_every_input() {
    let more = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    cold().signed_tx(Tx::default()).tx(more.clone()).rejects();
    cold().tx(more).accepts();
}

// ---------- Other: the spend is an Either, so the branch decides which key applies ----------

#[test]
fn missing_witness_is_a_satisfaction_failure() {
    let failure = vault().tx(tx_with(2, 1000)).run();
    assert!(failure.is_err(), "spend without SPEND witness must fail");
}
