mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Fixed deployment keys as written in the source.
const KEY_A: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const KEY_B: &str = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const KEY_C: &str = "f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9";

/// The fixture's test key 1 is the generator point, which is literal A, so the inheritance path
/// runs against the unmodified source. Keys B and C are not known test secrets, so those paths
/// run on a copy in which only that literal is replaced by test key `index`.
fn source_with_key(literal: &str, index: usize) -> String {
    let lit = format!("0x{literal}");
    assert!(SOURCE.contains(&lit), "literal {lit} not found in source");
    SOURCE.replace(&lit, &common::pubkey(index))
}

fn cold_source() -> String {
    source_with_key(KEY_B, 2)
}

fn refresh_source() -> String {
    source_with_key(KEY_C, 3)
}

/// Inheritance branch with the given signature literal, on the unmodified source.
fn inherit(sig: &str) -> Spend<'static> {
    Spend::new(SOURCE).witness("ACTION", &format!("Left({sig})"))
}

/// Default transaction with one input of the given sequence and version.
fn timed_tx(version: u32, sequence: u32) -> Tx {
    Tx { version, ..Tx::sequence(sequence) }
}

/// Two inputs; the executing input is `index`.
fn two_inputs(index: usize, first_sequence: u32, second_sequence: u32) -> Tx {
    Tx {
        inputs: vec![
            Input { sequence: first_sequence, ..Default::default() },
            Input { txid: [9; 32], sequence: second_sequence, ..Default::default() },
        ],
        index,
        ..Default::default()
    }
}

/// A valid refresh: output0 keeps the input script (0x51), output1 is a fee.
fn refresh_tx() -> Tx {
    Tx {
        outputs: vec![Output { script: vec![0x51], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    }
}

// ---------- fixture consistency ----------

#[test]
fn fixed_keys_match_fixture_keys() {
    // Test key 1 is the generator point = literal A. Key 2 and 3 stand in for B and C.
    assert_eq!(common::pubkey(1), format!("0x{KEY_A}"));
    assert!(SOURCE.contains(KEY_B) && SOURCE.contains(KEY_C));
}

// ---------- A: inheritance ----------

#[test]
fn inheritance_accepts_at_boundary() {
    inherit("@SIG1").tx(timed_tx(2, 25920)).accepts();
}

#[test]
fn inheritance_accepts_max_low16() {
    inherit("@SIG1").tx(timed_tx(2, 0x0000_ffff)).accepts();
}

#[test]
fn inheritance_accepts_unconstrained_high_bits() {
    // Bits 16-21 and 23-30 set; bit31 and bit22 clear; low16 = 25920.
    inherit("@SIG1").tx(timed_tx(2, 0x7fbf_6540)).accepts();
}

#[test]
fn inheritance_accepts_higher_version() {
    inherit("@SIG1").tx(timed_tx(3, 25920)).accepts();
}

#[test]
fn inheritance_rejects_version_1() {
    inherit("@SIG1").tx(timed_tx(1, 25920)).rejects();
}

#[test]
fn inheritance_rejects_version_0() {
    inherit("@SIG1").tx(timed_tx(0, 25920)).rejects();
}

#[test]
fn inheritance_rejects_low16_just_below() {
    inherit("@SIG1").tx(timed_tx(2, 25919)).rejects();
}

#[test]
fn inheritance_rejects_low16_zero() {
    inherit("@SIG1").tx(timed_tx(2, 0)).rejects();
}

#[test]
fn inheritance_rejects_bit31_set() {
    inherit("@SIG1").tx(timed_tx(2, 0x8000_6540)).rejects();
}

#[test]
fn inheritance_rejects_final_sequence() {
    inherit("@SIG1").tx(timed_tx(2, 0xffff_ffff)).rejects();
}

#[test]
fn inheritance_rejects_disabled_default_sequence() {
    // Default input sequence 0xfffffffe has bit31 set.
    inherit("@SIG1").tx(timed_tx(2, 0xffff_fffe)).rejects();
}

#[test]
fn inheritance_rejects_bit22_set() {
    inherit("@SIG1").tx(timed_tx(2, 0x0040_6540)).rejects();
}

#[test]
fn inheritance_timing_uses_executing_input_only() {
    // Input 0 is delayed but the executing input 1 is not: must reject.
    inherit("@SIG1").tx(two_inputs(1, 25920, 0xffff_ffff)).rejects();
    // Input 0 satisfies the rule but the executing input 1 does not: must reject.
    inherit("@SIG1").tx(two_inputs(1, 25920, 0)).rejects();
    // The executing input 1 satisfies the rule: accept, whatever input 0 holds.
    inherit("@SIG1").tx(two_inputs(1, 0xffff_ffff, 25920)).accepts();
}

#[test]
fn inheritance_accepts_unrestricted_outputs() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..timed_tx(2, 25920)
    };
    inherit("@SIG1").signed_tx(timed_tx(2, 25920)).tx(changed).rejects();
    let changed_signed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..timed_tx(2, 25920)
    };
    inherit("@SIG1").tx(changed_signed).accepts();
}

#[test]
fn inheritance_rejects_wrong_key() {
    inherit("@SIG2").tx(timed_tx(2, 25920)).rejects();
    inherit("@SIG3").tx(timed_tx(2, 25920)).rejects();
}

#[test]
fn inheritance_rejects_invalid_signature() {
    inherit("@INVALID").tx(timed_tx(2, 25920)).rejects();
}

// ---------- B: cold spending ----------

#[test]
fn cold_accepts_default_transaction() {
    Spend::new(&cold_source()).witness("ACTION", "Right(Left(@SIG2))").accepts();
}

#[test]
fn cold_accepts_without_timing_or_version_limits() {
    let src = cold_source();
    Spend::new(&src).witness("ACTION", "Right(Left(@SIG2))").tx(timed_tx(1, 0xffff_ffff)).accepts();
    Spend::new(&src).witness("ACTION", "Right(Left(@SIG2))").tx(timed_tx(0, 0)).accepts();
}

#[test]
fn cold_accepts_any_outputs() {
    let src = cold_source();
    let single = Tx { outputs: vec![Output::fee(5_000)], ..Default::default() };
    Spend::new(&src).witness("ACTION", "Right(Left(@SIG2))").tx(single).accepts();
}

#[test]
fn cold_rejects_wrong_key() {
    let src = cold_source();
    Spend::new(&src).witness("ACTION", "Right(Left(@SIG1))").rejects();
    Spend::new(&src).witness("ACTION", "Right(Left(@SIG3))").rejects();
}

#[test]
fn cold_rejects_invalid_signature() {
    let src = cold_source();
    Spend::new(&src).witness("ACTION", "Right(Left(@INVALID))").rejects();
}

// ---------- C: refresh ----------

#[test]
fn refresh_accepts_valid_two_output_transaction() {
    let src = refresh_source();
    Spend::new(&src).witness("ACTION", "Right(Right(@SIG3))").tx(refresh_tx()).accepts();
}

#[test]
fn refresh_accepts_without_timing_or_version_limits() {
    let src = refresh_source();
    let tx = Tx { version: 1, ..Tx::sequence(0xffff_ffff) };
    let tx = Tx { outputs: refresh_tx().outputs, ..tx };
    Spend::new(&src).witness("ACTION", "Right(Right(@SIG3))").tx(tx).accepts();
}

#[test]
fn refresh_accepts_changed_output0_amount_and_asset() {
    // Only the script is preserved; asset and amount of output0 are free.
    let src = refresh_source();
    let tx = Tx {
        outputs: vec![
            Output { asset: [7; 32], amount: 1, script: vec![0x51] },
            Output::fee(1_000),
        ],
        ..Default::default()
    };
    Spend::new(&src).witness("ACTION", "Right(Right(@SIG3))").tx(tx).accepts();
}

#[test]
fn refresh_accepts_any_fee_asset_and_amount() {
    let src = refresh_source();
    let tx = Tx {
        outputs: vec![
            Output { script: vec![0x51], ..Default::default() },
            Output { asset: [2; 32], amount: 500, script: vec![] },
        ],
        ..Default::default()
    };
    Spend::new(&src).witness("ACTION", "Right(Right(@SIG3))").tx(tx).accepts();
}

#[test]
fn refresh_accepts_when_current_script_is_other_than_0x51() {
    // The covenant state is the current script: output0 must match whatever it is.
    let src = refresh_source();
    let tx = Tx {
        inputs: vec![Input { script: vec![0x53], ..Default::default() }],
        outputs: vec![Output { script: vec![0x53], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    Spend::new(&src).witness("ACTION", "Right(Right(@SIG3))").tx(tx).accepts();
}

#[test]
fn refresh_rejects_one_output() {
    let src = refresh_source();
    let tx = Tx { outputs: vec![Output { script: vec![0x51], ..Default::default() }], ..Default::default() };
    Spend::new(&src).witness("ACTION", "Right(Right(@SIG3))").tx(tx).rejects();
}

#[test]
fn refresh_rejects_zero_outputs() {
    let src = refresh_source();
    let tx = Tx { outputs: vec![], ..Default::default() };
    Spend::new(&src).witness("ACTION", "Right(Right(@SIG3))").tx(tx).rejects();
}

#[test]
fn refresh_rejects_three_outputs() {
    let src = refresh_source();
    let mut tx = refresh_tx();
    tx.outputs.push(Output::fee(1));
    Spend::new(&src).witness("ACTION", "Right(Right(@SIG3))").tx(tx).rejects();
}

#[test]
fn refresh_rejects_changed_output0_script() {
    let src = refresh_source();
    let tx = Tx {
        outputs: vec![Output { script: vec![0x52], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    Spend::new(&src).witness("ACTION", "Right(Right(@SIG3))").tx(tx).rejects();
}

#[test]
fn refresh_rejects_empty_output0_script() {
    let src = refresh_source();
    let tx = Tx { outputs: vec![Output::fee(99_000), Output::fee(1_000)], ..Default::default() };
    Spend::new(&src).witness("ACTION", "Right(Right(@SIG3))").tx(tx).rejects();
}

#[test]
fn refresh_rejects_output1_with_script() {
    let src = refresh_source();
    let tx = Tx {
        outputs: vec![
            Output { script: vec![0x51], ..Default::default() },
            Output { amount: 1_000, script: vec![0x52], ..Default::default() },
        ],
        ..Default::default()
    };
    Spend::new(&src).witness("ACTION", "Right(Right(@SIG3))").tx(tx).rejects();
}

#[test]
fn refresh_rejects_wrong_key() {
    let src = refresh_source();
    Spend::new(&src).witness("ACTION", "Right(Right(@SIG1))").tx(refresh_tx()).rejects();
    Spend::new(&src).witness("ACTION", "Right(Right(@SIG2))").tx(refresh_tx()).rejects();
}

#[test]
fn refresh_rejects_invalid_signature() {
    let src = refresh_source();
    Spend::new(&src).witness("ACTION", "Right(Right(@INVALID))").tx(refresh_tx()).rejects();
}

#[test]
fn refresh_signature_covers_outputs() {
    let src = refresh_source();
    let changed = Tx {
        outputs: vec![Output { amount: 1, script: vec![0x51], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    Spend::new(&src).witness("ACTION", "Right(Right(@SIG3))").signed_tx(refresh_tx()).tx(changed).rejects();
}

#[test]
fn key_a_signature_cannot_refresh() {
    // Key A signs in the inheritance slot only; a valid refresh tx with it in the refresh slot fails.
    let src = refresh_source();
    Spend::new(&src).witness("ACTION", "Right(Right(@SIG1))").tx(refresh_tx()).rejects();
}
