mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Test keys: @PK1 = A, @PK2 = B, @PK3 = C (secrets 1, 2, 3 are the generator multiples).
// ACTION witness: Left = inheritance (A), Right(Left) = cold (B), Right(Right) = refresh (C).

fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
}

fn inherit(sig: &str) -> Spend<'static> {
    spend().witness("ACTION", &format!("Left({sig})"))
}

fn cold(sig: &str) -> Spend<'static> {
    spend().witness("ACTION", &format!("Right(Left({sig}))"))
}

fn refresh(sig: &str) -> Spend<'static> {
    spend().witness("ACTION", &format!("Right(Right({sig}))"))
}

/// Default transaction (version 2, one input) with the given version and input-0 sequence.
fn tx_seq(version: u32, sequence: u32) -> Tx {
    Tx { version, ..Tx::sequence(sequence) }
}

/// Two inputs: input 0 has a final sequence, input 1 has a qualifying sequence (25920).
fn two_inputs(index: usize) -> Tx {
    Tx {
        index,
        inputs: vec![
            Input { sequence: 0xffff_ffff, ..Default::default() },
            Input { sequence: 25920, ..Default::default() },
        ],
        ..Default::default()
    }
}

/// Refresh-shaped transaction: output0 keeps the input script (0x51), output1 is a fee.
fn refresh_tx() -> Tx {
    Tx {
        outputs: vec![
            Output { script: vec![0x51], amount: 99_000, ..Default::default() },
            Output::fee(1_000),
        ],
        ..Default::default()
    }
}

// ---------- Inheritance (key A, ACTION = Left) ----------

#[test]
fn inheritance_accepts_at_boundary() {
    inherit("@SIG1").tx(tx_seq(2, 25920)).accepts();
}

#[test]
fn inheritance_accepts_other_qualifying_sequences() {
    inherit("@SIG1").tx(tx_seq(2, 0x0000_ffff)).accepts();
    inherit("@SIG1").tx(tx_seq(3, 0x0000_ffff)).accepts();
    // bit20 set, bit22 clear, low16 = 25920: only bits 31, 22 and low16 are checked.
    inherit("@SIG1").tx(tx_seq(2, 0x0010_6540)).accepts();
}

#[test]
fn inheritance_rejects_low16_below_threshold() {
    inherit("@SIG1").tx(tx_seq(2, 25919)).rejects();
    inherit("@SIG1").tx(tx_seq(2, 0)).rejects();
    inherit("@SIG1").tx(tx_seq(2, 0x0000_653f)).rejects();
}

#[test]
fn inheritance_rejects_disable_flag_bit31() {
    // Final sequence and the default non-final sequence both have bit31 set.
    inherit("@SIG1").tx(tx_seq(2, 0xffff_ffff)).rejects();
    inherit("@SIG1").tx(tx_seq(2, 0xffff_fffe)).rejects();
    inherit("@SIG1").tx(tx_seq(2, 0x8000_6540)).rejects();
}

#[test]
fn inheritance_rejects_type_flag_bit22() {
    inherit("@SIG1").tx(tx_seq(2, 0x0040_6540)).rejects();
    inherit("@SIG1").tx(tx_seq(2, 0x0040_ffff)).rejects();
}

#[test]
fn inheritance_rejects_version_below_2() {
    inherit("@SIG1").tx(tx_seq(1, 25920)).rejects();
    inherit("@SIG1").tx(tx_seq(0, 25920)).rejects();
}

#[test]
fn inheritance_uses_current_input_only() {
    // Input 1 qualifies, input 0 (the executing one) does not: must reject.
    let mut tx = two_inputs(0);
    tx.inputs[0].sequence = 0;
    inherit("@SIG1").tx(tx).rejects();
    // Input 0 qualifies, input 1 (the executing one) does not: must reject.
    let mut tx = two_inputs(1);
    tx.inputs[1].sequence = 0xffff_ffff;
    inherit("@SIG1").tx(tx).rejects();
}

#[test]
fn inheritance_executing_input_qualifies_among_others() {
    // Executing input 1 qualifies; input 0 is final. Accepts.
    inherit("@SIG1").tx(two_inputs(1)).accepts();
    // Executing input 0 is final, input 1 qualifies. Rejects.
    inherit("@SIG1").tx(two_inputs(0)).rejects();
}

#[test]
fn inheritance_rejects_other_keys() {
    inherit("@SIG2").tx(tx_seq(2, 25920)).rejects();
    inherit("@SIG3").tx(tx_seq(2, 25920)).rejects();
    inherit("@INVALID").tx(tx_seq(2, 25920)).rejects();
}

#[test]
fn inheritance_signature_covers_transaction() {
    let base = tx_seq(2, 25920);
    let changed = Tx { locktime: 1, ..tx_seq(2, 25920) };
    inherit("@SIG1").signed_tx(base.clone()).tx(changed).rejects();
    inherit("@SIG1").signed_tx(base.clone()).tx(base).accepts();
}

#[test]
fn inheritance_leaves_outputs_and_amounts_unrestricted() {
    let tx = Tx {
        outputs: vec![Output { amount: 1, asset: [5; 32], script: vec![0x53] }, Output::fee(7)],
        ..tx_seq(2, 25920)
    };
    inherit("@SIG1").tx(tx).accepts();
}

// ---------- Cold spending (key B, ACTION = Right(Left)) ----------

#[test]
fn cold_accepts_default_transaction() {
    cold("@SIG2").tx(Tx::default()).accepts();
}

#[test]
fn cold_has_no_further_constraints() {
    cold("@SIG2").tx(tx_seq(1, 0)).accepts();
    cold("@SIG2").tx(tx_seq(0, 0xffff_ffff)).accepts();
    cold("@SIG2").tx(Tx { locktime: 500_000, ..tx_seq(2, 0x0040_0000) }).accepts();
    cold("@SIG2").tx(two_inputs(0)).accepts();
    cold("@SIG2").tx(two_inputs(1)).accepts();
    let many_outputs = Tx {
        outputs: vec![Output::default(), Output::default(), Output::fee(500)],
        ..Default::default()
    };
    cold("@SIG2").tx(many_outputs).accepts();
}

#[test]
fn cold_rejects_other_keys() {
    cold("@SIG1").tx(Tx::default()).rejects();
    cold("@SIG3").tx(Tx::default()).rejects();
    cold("@INVALID").tx(Tx::default()).rejects();
}

#[test]
fn cold_signature_covers_outputs() {
    let changed = Tx { outputs: vec![Output::fee(98_999)], ..Default::default() };
    cold("@SIG2").signed_tx(Tx::default()).tx(changed).rejects();
}

// ---------- Refresh (key C, ACTION = Right(Right)) ----------

#[test]
fn refresh_accepts_covenant_shape() {
    refresh("@SIG3").tx(refresh_tx()).accepts();
}

#[test]
fn refresh_accepts_changed_amount_asset_and_fee_asset() {
    // Only the script hash of output0 and the fee-ness of output1 are checked.
    let tx = Tx {
        outputs: vec![
            Output { asset: [9; 32], amount: 1, script: vec![0x51] },
            Output { asset: [7; 32], amount: 5, script: vec![] },
        ],
        ..Default::default()
    };
    refresh("@SIG3").tx(tx).accepts();
}

#[test]
fn refresh_accepts_unrelated_transaction_fields() {
    refresh("@SIG3").tx(Tx { version: 1, ..refresh_tx() }).accepts();
    refresh("@SIG3").tx(Tx { locktime: 1234, ..refresh_tx() }).accepts();
    refresh("@SIG3").tx(Tx { inputs: vec![Input { sequence: 0, ..Default::default() }], ..refresh_tx() }).accepts();
}

#[test]
fn refresh_rejects_wrong_output_count() {
    let one = Tx { outputs: vec![Output { script: vec![0x51], ..Default::default() }], ..Default::default() };
    refresh("@SIG3").tx(one).rejects();
    let mut three = refresh_tx();
    three.outputs.push(Output::fee(1));
    refresh("@SIG3").tx(three).rejects();
}

#[test]
fn refresh_rejects_changed_output0_script() {
    // Default output0 script is 0x52, which differs from the input script 0x51.
    refresh("@SIG3").tx(Tx::default()).rejects();
    let mut tx = refresh_tx();
    tx.outputs[0].script = vec![0x51, 0x51];
    refresh("@SIG3").tx(tx).rejects();
}

#[test]
fn refresh_rejects_output0_script_equal_only_when_input_differs() {
    // Input script 0x52 while output0 keeps 0x51: the spent script hash differs.
    let mut tx = refresh_tx();
    tx.inputs[0].script = vec![0x52];
    refresh("@SIG3").tx(tx).rejects();
}

#[test]
fn refresh_rejects_output1_not_fee() {
    let mut tx = refresh_tx();
    tx.outputs[1].script = vec![0x52];
    refresh("@SIG3").tx(tx).rejects();
}

#[test]
fn refresh_rejects_fee_output_in_position0() {
    // Swapped: output0 is a fee (empty script), so its script hash cannot match 0x51.
    let tx = Tx {
        outputs: vec![Output::fee(1_000), Output { script: vec![0x51], ..Default::default() }],
        ..Default::default()
    };
    refresh("@SIG3").tx(tx).rejects();
}

#[test]
fn refresh_rejects_other_keys() {
    refresh("@SIG1").tx(refresh_tx()).rejects();
    refresh("@SIG2").tx(refresh_tx()).rejects();
    refresh("@INVALID").tx(refresh_tx()).rejects();
    // Key C signature placed in another branch.
    inherit("@SIG3").tx(refresh_tx()).rejects();
    cold("@SIG3").tx(refresh_tx()).rejects();
}

#[test]
fn refresh_signature_covers_outputs() {
    let extra = Tx {
        outputs: vec![
            Output { script: vec![0x51], ..Default::default() },
            Output::fee(1_000),
            Output::fee(1),
        ],
        ..Default::default()
    };
    refresh("@SIG3").signed_tx(refresh_tx()).tx(extra).rejects();
}
