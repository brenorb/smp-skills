mod common;
use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// The literal the request fixes. It must not be altered to make any test pass.
const LITERAL_LINE: &str =
    "    let expected: u256 = 0xae3d019b30529c6044d2b3d7ee2e0ee5db51a7f05ed5db8f089cd5d455f1fc5d;\n    assert!(jet::eq_256(digest, expected));\n";

/// Variant used only to show that the whole digest pipeline executes to completion for a
/// given transaction shape: the final gate compares the digest with itself, so it accepts
/// exactly when every jet and hash step succeeds. It is NOT the requested deployment.
fn pipeline_variant() -> String {
    assert!(SOURCE.contains(LITERAL_LINE), "literal assertion block not found in source");
    SOURCE.replace(LITERAL_LINE, "    assert!(jet::eq_256(digest, digest));\n")
}

fn two_inputs(index: u32) -> Tx {
    Tx {
        inputs: vec![(0xffff_fffe, Vec::new()), (0, vec![0xaa, 0xbb])],
        index,
        ..Tx::default()
    }
}

fn assert_rejected(tx: Tx, label: &str) {
    let error = evaluate(SOURCE, &tx).expect_err(&format!("{label}: spend must be rejected"));
    assert_eq!(
        error.stage, "execution",
        "{label}: expected the commitment assertion to fail at execution, got {error:?}"
    );
}

#[test]
fn source_compiles_with_no_parameters_or_witnesses() {
    let error = evaluate(SOURCE, &Tx::default()).expect_err("literal commitment must not match");
    assert_ne!(error.stage, "compilation", "{error:?}");
    assert_ne!(error.stage, "satisfaction", "{error:?}");
}

#[test]
fn source_contains_the_requested_literal_exactly_once() {
    // The header comment also mentions the digest, so count only the executable binding.
    let binding = "let expected: u256 = 0xae3d019b30529c6044d2b3d7ee2e0ee5db51a7f05ed5db8f089cd5d455f1fc5d;";
    assert_eq!(SOURCE.matches(binding).count(), 1);
}

#[test]
fn default_fixture_transaction_is_rejected() {
    assert_rejected(Tx::default(), "default fixture transaction");
}

#[test]
fn rejects_altered_version() {
    assert_rejected(Tx { version: 1, ..Tx::default() }, "version 1");
    assert_rejected(Tx { version: 3, ..Tx::default() }, "version 3");
}

#[test]
fn rejects_altered_lock_time() {
    assert_rejected(Tx { locktime: 1, ..Tx::default() }, "lock height 1");
    assert_rejected(Tx { locktime: 500_000_000, ..Tx::default() }, "lock time 500000000");
}

#[test]
fn rejects_altered_sequence() {
    assert_rejected(
        Tx { inputs: vec![(0xffff_ffff, Vec::new())], ..Tx::default() },
        "final sequence",
    );
    assert_rejected(Tx { inputs: vec![(0, Vec::new())], ..Tx::default() }, "zero sequence");
}

#[test]
fn rejects_altered_script_sig() {
    assert_rejected(
        Tx { inputs: vec![(0xffff_fffe, vec![0x51])], ..Tx::default() },
        "non-empty scriptSig",
    );
}

#[test]
fn rejects_additional_input_and_other_index() {
    assert_rejected(two_inputs(0), "two inputs, index 0");
    assert_rejected(two_inputs(1), "two inputs, index 1");
}

#[test]
fn rejects_altered_output_set() {
    assert_rejected(Tx { outputs: vec![99_998], ..Tx::default() }, "altered output value");
    assert_rejected(Tx { outputs: vec![99_999, 1], ..Tx::default() }, "extra output");
    assert_rejected(Tx { outputs: vec![], ..Tx::default() }, "no outputs");
}

#[test]
fn pipeline_executes_to_completion_for_each_transaction_shape() {
    // With the self-comparison gate, acceptance proves that every component (version,
    // lock time, script-sig hash, input count, sequence hash, output count, outputs hash,
    // index) is read and hashed without a failing native operation, for each shape.
    let variant = pipeline_variant();
    let shapes = [
        Tx::default(),
        Tx { version: 1, ..Tx::default() },
        Tx { locktime: 500_000_000, ..Tx::default() },
        Tx { inputs: vec![(0xffff_ffff, Vec::new())], ..Tx::default() },
        Tx { inputs: vec![(0xffff_fffe, vec![0x51])], ..Tx::default() },
        two_inputs(0),
        two_inputs(1),
        Tx { outputs: vec![99_999, 1], ..Tx::default() },
        Tx { outputs: vec![], ..Tx::default() },
    ];
    for shape in shapes {
        let label = format!("{shape:?}");
        evaluate(&variant, &shape)
            .unwrap_or_else(|error| panic!("pipeline failed for {label}: {error:?}"));
    }
}

#[test]
fn literal_gate_is_the_only_difference_from_pipeline_variant() {
    // The same transaction is accepted by the pipeline variant and rejected by the literal.
    let tx = Tx::default();
    assert!(evaluate(&pipeline_variant(), &tx).is_ok());
    assert_rejected(tx, "literal gate on the same transaction");
}
