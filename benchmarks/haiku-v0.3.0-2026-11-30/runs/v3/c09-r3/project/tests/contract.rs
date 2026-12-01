mod common;
use common::{Input, Output, Spend, Tx, pubkey};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Witness ACTION: Either<Signature, Either<Signature, Signature>>.
// Secret 1 = key A (generator), secret 2 = key B (2G), secret 3 = key C (3G).
const INHERIT: &str = "Left(@SIG1)";
const COLD: &str = "Right(Left(@SIG2))";
const REFRESH: &str = "Right(Right(@SIG3))";

fn spend<'a>(action: &str) -> Spend<'a> {
    Spend::new(SOURCE).witness("ACTION", action)
}

/// Version 2 transaction whose only input has the given sequence.
fn inherit_tx(sequence: u32) -> Tx {
    Tx { version: 2, ..Tx::sequence(sequence) }
}

/// Refresh shape: output 0 keeps the spent script (0x51), output 1 is a fee.
fn refresh_outputs() -> Vec<Output> {
    vec![Output { script: vec![0x51], ..Default::default() }, Output::fee(1_000)]
}

fn refresh_tx() -> Tx {
    Tx { outputs: refresh_outputs(), ..Default::default() }
}

#[test]
fn fixed_keys_are_secrets_one_two_three() {
    assert_eq!(pubkey(1), "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
    assert_eq!(pubkey(2), "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5");
    assert_eq!(pubkey(3), "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9");
}

// ---- Inheritance (key A) ----

#[test]
fn inheritance_accepts_at_sequence_boundary() {
    spend(INHERIT).tx(inherit_tx(25920)).accepts();
}

#[test]
fn inheritance_accepts_above_boundary_and_unconstrained_bits() {
    spend(INHERIT).tx(inherit_tx(65535)).accepts();
    // Bit 20 is outside bit31, bit22 and the low16 distance; it does not matter.
    spend(INHERIT).tx(inherit_tx(25920 | (1 << 20))).accepts();
}

#[test]
fn inheritance_rejects_below_sequence_boundary() {
    spend(INHERIT).tx(inherit_tx(25919)).rejects();
    spend(INHERIT).tx(inherit_tx(0)).rejects();
}

#[test]
fn inheritance_rejects_version_below_two() {
    spend(INHERIT).tx(Tx { version: 1, ..Tx::sequence(25920) }).rejects();
    spend(INHERIT).tx(Tx { version: 0, ..Tx::sequence(25920) }).rejects();
}

#[test]
fn inheritance_rejects_time_based_sequence() {
    // bit22 set: time-based lock, even though the low16 value is large enough.
    spend(INHERIT).tx(inherit_tx(25920 | (1 << 22))).rejects();
    spend(INHERIT).tx(inherit_tx((1 << 22) | 65535)).rejects();
}

#[test]
fn inheritance_rejects_disabled_sequence() {
    // bit31 set: relative lock disabled.
    spend(INHERIT).tx(inherit_tx(0x8000_0000 | 25920)).rejects();
    spend(INHERIT).tx(inherit_tx(0xffff_ffff)).rejects();
    spend(INHERIT).tx(inherit_tx(0xffff_fffe)).rejects();
}

#[test]
fn inheritance_rejects_wrong_or_invalid_signature() {
    spend("Left(@SIG2)").tx(inherit_tx(25920)).rejects();
    spend("Left(@SIG3)").tx(inherit_tx(25920)).rejects();
    spend("Left(@INVALID)").tx(inherit_tx(25920)).rejects();
}

#[test]
fn inheritance_ignores_other_inputs_sequences() {
    // Executing input 0 has a 0 sequence; input 1 has the lock. Must reject.
    let other_has_lock = Tx {
        version: 2,
        inputs: vec![
            Input { sequence: 0, ..Default::default() },
            Input { txid: [9; 32], sequence: 25920, ..Default::default() },
        ],
        index: 0,
        ..Default::default()
    };
    spend(INHERIT).tx(other_has_lock.clone()).rejects();
    // Same transaction executed at input 1 uses its own sequence: accepts.
    spend(INHERIT).tx(Tx { index: 1, ..other_has_lock }).accepts();
}

#[test]
fn inheritance_does_not_constrain_outputs() {
    let many = Tx {
        version: 2,
        outputs: vec![
            Output { amount: 50_000, script: vec![0x53], ..Default::default() },
            Output { amount: 40_000, script: vec![0x54], ..Default::default() },
            Output::fee(9_000),
        ],
        ..Tx::sequence(25920)
    };
    spend(INHERIT).tx(many).accepts();
}

// ---- Cold spending (key B) ----

#[test]
fn cold_accepts_default_transaction() {
    spend(COLD).accepts();
}

#[test]
fn cold_accepts_without_relative_lock_or_v2() {
    spend(COLD).tx(Tx { version: 1, ..Tx::sequence(0) }).accepts();
    spend(COLD).tx(Tx::sequence(0x8000_0000)).accepts();
}

#[test]
fn cold_accepts_unrestricted_outputs() {
    let odd = Tx {
        outputs: vec![Output { amount: 1, script: vec![0x55], ..Default::default() }],
        ..Default::default()
    };
    spend(COLD).tx(odd).accepts();
}

#[test]
fn cold_rejects_other_keys_and_invalid() {
    spend("Right(Left(@SIG1))").rejects();
    spend("Right(Left(@SIG3))").rejects();
    spend("Right(Left(@INVALID))").rejects();
}

// ---- Refresh (key C) ----

#[test]
fn refresh_accepts_same_script_and_fee_output() {
    spend(REFRESH).tx(refresh_tx()).accepts();
}

#[test]
fn refresh_accepts_changed_amount_asset_and_fee() {
    // Only the script of output 0 is fixed; its asset/amount and the fee amount are free.
    let outputs = vec![
        Output { asset: [2; 32], amount: 12_345, script: vec![0x51] },
        Output { asset: [7; 32], amount: 5_000, script: vec![] },
    ];
    spend(REFRESH).tx(Tx { outputs, ..Default::default() }).accepts();
}

#[test]
fn refresh_is_not_limited_by_version_or_sequence() {
    let tx = Tx {
        version: 1,
        inputs: vec![Input { sequence: 0, ..Default::default() }],
        outputs: refresh_outputs(),
        ..Default::default()
    };
    spend(REFRESH).tx(tx).accepts();
}

#[test]
fn refresh_rejects_one_output() {
    let tx = Tx { outputs: vec![Output { script: vec![0x51], ..Default::default() }], ..Default::default() };
    spend(REFRESH).tx(tx).rejects();
}

#[test]
fn refresh_rejects_three_outputs() {
    let mut outputs = refresh_outputs();
    outputs.push(Output { script: vec![0x56], ..Default::default() });
    spend(REFRESH).tx(Tx { outputs, ..Default::default() }).rejects();
}

#[test]
fn refresh_rejects_changed_output0_script() {
    // Default output script is 0x52, not the spent 0x51.
    let tx = Tx { outputs: vec![Output::default(), Output::fee(1_000)], ..Default::default() };
    spend(REFRESH).tx(tx).rejects();
}

#[test]
fn refresh_rejects_non_fee_output1() {
    let outputs = vec![
        Output { script: vec![0x51], ..Default::default() },
        Output { amount: 1_000, script: vec![0x52], ..Default::default() },
    ];
    spend(REFRESH).tx(Tx { outputs, ..Default::default() }).rejects();
}

#[test]
fn refresh_rejects_fee_output_in_position_zero() {
    // Output 0 is an empty-script fee, so its script hash differs from the spent script.
    let outputs = vec![Output::fee(1_000), Output { script: vec![0x51], ..Default::default() }];
    spend(REFRESH).tx(Tx { outputs, ..Default::default() }).rejects();
}

#[test]
fn refresh_rejects_wrong_key_and_invalid_signature() {
    spend("Right(Right(@SIG1))").tx(refresh_tx()).rejects();
    spend("Right(Right(@SIG2))").tx(refresh_tx()).rejects();
    spend("Right(Right(@INVALID))").tx(refresh_tx()).rejects();
}

#[test]
fn refresh_signature_covers_outputs() {
    // Signature made for the accepted outputs; execution sees changed amounts.
    let changed = Tx {
        outputs: vec![
            Output { script: vec![0x51], amount: 50_000, ..Default::default() },
            Output::fee(50_000),
        ],
        ..Default::default()
    };
    spend(REFRESH).signed_tx(refresh_tx()).tx(changed.clone()).rejects();
    spend(REFRESH).tx(changed).accepts();
}
