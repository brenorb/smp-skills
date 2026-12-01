mod common;
use common::{Input, Output, Spend, Tx, pubkey};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Fixed deployment keys from the request. Test secrets 1, 2 and 3 are the points 1G, 2G and 3G,
// which are exactly A, B and C.
const A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const C: &str = "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9";

// Witness branches: Left = inheritance (A), Right(Left) = cold (B), Right(Right) = refresh (C).
// @SIGn signs sig_all_hash with test secret n; @SIG1 = A, @SIG2 = B, @SIG3 = C.
fn run(action: &str, tx: Tx) -> Spend<'static> {
    Spend::new(SOURCE).witness("ACTION", action).tx(tx)
}

// Inheritance base: version 2 and a current input with a valid relative block lock.
fn inheritance_tx(version: u32, sequence: u32) -> Tx {
    Tx { version, ..Tx::sequence(sequence) }
}

// Refresh base: the default input script is 0x51; output0 keeps it, output1 is a fee.
fn refresh_tx() -> Tx {
    Tx {
        outputs: vec![Output { script: vec![0x51], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    }
}

fn refresh_outputs(outputs: Vec<Output>) -> Tx {
    Tx { outputs, ..Default::default() }
}

fn cold_tx() -> Tx {
    Tx::default()
}

#[test]
fn fixed_keys_are_test_secrets_1_to_3() {
    assert_eq!(pubkey(1), A);
    assert_eq!(pubkey(2), B);
    assert_eq!(pubkey(3), C);
}

// ---------- Inheritance (Left, key A) ----------

#[test]
fn inheritance_accepts_at_sequence_boundary() {
    run("Left(@SIG1)", inheritance_tx(2, 25920)).accepts();
    run("Left(@SIG1)", inheritance_tx(2, 25921)).accepts();
    run("Left(@SIG1)", inheritance_tx(2, 0xffff)).accepts();
}

#[test]
fn inheritance_accepts_version_3_and_upper_bits_ignored() {
    run("Left(@SIG1)", inheritance_tx(3, 25920)).accepts();
    // Bits 16..21 are not constrained; only bit31, bit22 and low16 are.
    run("Left(@SIG1)", inheritance_tx(2, 0x0001_6540)).accepts();
    run("Left(@SIG1)", inheritance_tx(2, 0x0020_6540)).accepts();
}

#[test]
fn inheritance_accepts_other_inputs_and_outputs_unchanged_by_request() {
    let other = Tx {
        inputs: vec![
            Input { sequence: 25920, ..Default::default() },
            Input { txid: [9; 32], sequence: 0xffff_ffff, ..Default::default() },
            Input { txid: [8; 32], sequence: 0x8000_0000, ..Default::default() },
        ],
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(5), Output::default()],
        locktime: 12345,
        ..Default::default()
    };
    run("Left(@SIG1)", other).accepts();
}

#[test]
fn inheritance_rejects_below_sequence_threshold() {
    run("Left(@SIG1)", inheritance_tx(2, 25919)).rejects();
    run("Left(@SIG1)", inheritance_tx(2, 0)).rejects();
    run("Left(@SIG1)", inheritance_tx(2, 1000)).rejects();
}

#[test]
fn inheritance_rejects_disabled_sequence() {
    // Default final sequence 0xfffffffe has bit31 set.
    run("Left(@SIG1)", Tx::default()).rejects();
    run("Left(@SIG1)", inheritance_tx(2, 0x8000_6540)).rejects();
}

#[test]
fn inheritance_rejects_time_based_sequence() {
    run("Left(@SIG1)", inheritance_tx(2, 0x0040_6540)).rejects();
    run("Left(@SIG1)", inheritance_tx(2, 0x00ff_ffff)).rejects();
}

#[test]
fn inheritance_rejects_version_below_2() {
    run("Left(@SIG1)", inheritance_tx(1, 25920)).rejects();
    run("Left(@SIG1)", inheritance_tx(0, 25920)).rejects();
}

#[test]
fn inheritance_rejects_wrong_or_invalid_signature() {
    run("Left(@SIG2)", inheritance_tx(2, 25920)).rejects();
    run("Left(@SIG3)", inheritance_tx(2, 25920)).rejects();
    run("Left(@INVALID)", inheritance_tx(2, 25920)).rejects();
}

#[test]
fn inheritance_signature_covers_sequence_locktime_and_outputs() {
    let base = inheritance_tx(2, 25920);
    let mut changed_sequence = base.clone();
    changed_sequence.inputs[0].sequence = 30000;
    run("Left(@SIG1)", changed_sequence).signed_tx(base.clone()).rejects();

    let mut changed_lock = base.clone();
    changed_lock.locktime = 7;
    run("Left(@SIG1)", changed_lock).signed_tx(base.clone()).rejects();

    let mut changed_outputs = base.clone();
    changed_outputs.outputs[0].amount = 1;
    run("Left(@SIG1)", changed_outputs).signed_tx(base).rejects();
}

// ---------- Cold spending (Right(Left), key B) ----------

#[test]
fn cold_accepts_default_transaction() {
    run("Right(Left(@SIG2))", cold_tx()).accepts();
}

#[test]
fn cold_accepts_without_other_constraints() {
    // Version 1, a relative/time-based or disabled sequence, a locktime and any outputs.
    run("Right(Left(@SIG2))", Tx { version: 1, ..Tx::sequence(0) }).accepts();
    run("Right(Left(@SIG2))", Tx::sequence(0x0040_0001)).accepts();
    run("Right(Left(@SIG2))", Tx::sequence(0xffff_ffff)).accepts();
    run("Right(Left(@SIG2))", Tx { locktime: 500_000, ..Default::default() }).accepts();
    run(
        "Right(Left(@SIG2))",
        Tx {
            outputs: vec![Output::default(), Output::default(), Output::fee(1)],
            ..Default::default()
        },
    )
    .accepts();
    run("Right(Left(@SIG2))", Tx { outputs: vec![], ..Default::default() }).accepts();
}

#[test]
fn cold_rejects_wrong_or_invalid_signature() {
    run("Right(Left(@SIG1))", cold_tx()).rejects();
    run("Right(Left(@SIG3))", cold_tx()).rejects();
    run("Right(Left(@INVALID))", cold_tx()).rejects();
}

#[test]
fn cold_signature_covers_outputs() {
    let base = cold_tx();
    let mut changed = base.clone();
    changed.outputs[0].amount = 1;
    run("Right(Left(@SIG2))", changed).signed_tx(base).rejects();
}

// ---------- Refresh (Right(Right), key C) ----------

#[test]
fn refresh_accepts_exact_shape() {
    run("Right(Right(@SIG3))", refresh_tx()).accepts();
}

#[test]
fn refresh_does_not_restrict_output0_amount_or_asset() {
    run(
        "Right(Right(@SIG3))",
        refresh_outputs(vec![
            Output { asset: [2; 32], amount: 1, script: vec![0x51] },
            Output::fee(98_999),
        ]),
    )
    .accepts();
}

#[test]
fn refresh_does_not_cap_fee_or_fix_fee_asset() {
    run(
        "Right(Right(@SIG3))",
        refresh_outputs(vec![
            Output { script: vec![0x51], ..Default::default() },
            Output { asset: [7; 32], amount: 5, script: vec![] },
        ]),
    )
    .accepts();
    run(
        "Right(Right(@SIG3))",
        refresh_outputs(vec![
            Output { script: vec![0x51], ..Default::default() },
            Output::fee(0),
        ]),
    )
    .accepts();
}

#[test]
fn refresh_accepts_other_input_fields_unrequested() {
    let tx = Tx {
        version: 1,
        locktime: 9,
        inputs: vec![
            Input { sequence: 0, ..Default::default() },
            Input { txid: [5; 32], sequence: 0x0040_0000, ..Default::default() },
        ],
        ..refresh_tx()
    };
    run("Right(Right(@SIG3))", tx).accepts();
}

#[test]
fn refresh_rejects_changed_output0_script() {
    run(
        "Right(Right(@SIG3))",
        refresh_outputs(vec![Output::default(), Output::fee(1_000)]),
    )
    .rejects();
}

#[test]
fn refresh_rejects_wrong_output_count() {
    run(
        "Right(Right(@SIG3))",
        refresh_outputs(vec![Output { script: vec![0x51], ..Default::default() }]),
    )
    .rejects();
    run(
        "Right(Right(@SIG3))",
        refresh_outputs(vec![
            Output { script: vec![0x51], ..Default::default() },
            Output::fee(1_000),
            Output::fee(1),
        ]),
    )
    .rejects();
}

#[test]
fn refresh_rejects_nonempty_output1_script() {
    run(
        "Right(Right(@SIG3))",
        refresh_outputs(vec![
            Output { script: vec![0x51], ..Default::default() },
            Output { script: vec![0x51], amount: 1_000, ..Default::default() },
        ]),
    )
    .rejects();
}

#[test]
fn refresh_rejects_swapped_outputs() {
    run(
        "Right(Right(@SIG3))",
        refresh_outputs(vec![Output::fee(1_000), Output { script: vec![0x51], ..Default::default() }]),
    )
    .rejects();
}

#[test]
fn refresh_rejects_wrong_or_invalid_signature() {
    run("Right(Right(@SIG1))", refresh_tx()).rejects();
    run("Right(Right(@SIG2))", refresh_tx()).rejects();
    run("Right(Right(@INVALID))", refresh_tx()).rejects();
}

#[test]
fn refresh_signature_covers_outputs() {
    let base = refresh_tx();
    let mut changed = base.clone();
    changed.outputs[1].amount = 2_000;
    run("Right(Right(@SIG3))", changed).signed_tx(base).rejects();
}

#[test]
fn refresh_key_is_not_accepted_on_other_branches() {
    run("Left(@SIG3)", inheritance_tx(2, 25920)).rejects();
    run("Right(Left(@SIG3))", cold_tx()).rejects();
}
