mod common;

use common::{evaluate, Failure, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
const PARAMETERS: [(&str, &str); 3] = [
    ("SENDER", "@PK1"),
    ("RECIPIENT", "@PK2"),
    ("ESCROW", "@PK3"),
];

fn spend(witness: &str, tx: Tx) -> Result<(), Failure> {
    evaluate(SOURCE, &PARAMETERS, &[("SPEND", witness)], tx)
}

fn assert_execution_rejection(result: Result<(), Failure>) {
    let error = result.expect_err("spend should be rejected");
    assert_eq!(error.stage, "execution", "unexpected failure: {error:?}");
}

#[test]
fn every_pair_can_agree_immediately() {
    for witness in [
        "Left((Some(@SIG1), Some(@SIG2), None))",
        "Left((Some(@SIG1), None, Some(@SIG3)))",
        "Left((None, Some(@SIG2), Some(@SIG3)))",
    ] {
        spend(witness, Tx::default()).expect("each pair should authorize an immediate spend");
    }
}

#[test]
fn agreement_requires_exactly_two_valid_signatures() {
    for witness in [
        "Left((None, None, None))",
        "Left((Some(@SIG1), None, None))",
        "Left((None, Some(@SIG2), None))",
        "Left((None, None, Some(@SIG3)))",
        "Left((Some(@SIG1), Some(@SIG2), Some(@SIG3)))",
    ] {
        assert_execution_rejection(spend(witness, Tx::default()));
    }
}

#[test]
fn every_present_agreement_signature_must_be_valid() {
    assert_execution_rejection(spend(
        "Left((Some(@INVALID), Some(@SIG2), None))",
        Tx::default(),
    ));
    assert_execution_rejection(spend(
        "Left((Some(@SIG1), Some(@SIG2), Some(@INVALID)))",
        Tx::default(),
    ));
}

#[test]
fn sender_can_refund_at_or_after_the_relative_delay() {
    spend("Right(@SIG1)", Tx { sequence: 1000, ..Tx::default() })
        .expect("sender refund should work at the 1000-block boundary");
    spend("Right(@SIG1)", Tx { sequence: 1001, ..Tx::default() })
        .expect("sender refund should work above the boundary");
}

#[test]
fn refund_rejects_wrong_signer_and_insufficient_or_invalid_delay() {
    for witness in ["Right(@SIG2)", "Right(@SIG3)", "Right(@INVALID)"] {
        assert_execution_rejection(spend(
            witness,
            Tx { sequence: 1000, ..Tx::default() },
        ));
    }
    assert_execution_rejection(spend(
        "Right(@SIG1)",
        Tx { sequence: 999, ..Tx::default() },
    ));
}

#[test]
fn refund_checks_this_inputs_block_sequence_and_version() {
    for tx in [
        Tx { sequence: 0xffff_ffff, ..Tx::default() },
        Tx { sequence: 0x8000_03e8, ..Tx::default() },
        Tx { sequence: 0x0040_03e8, ..Tx::default() },
        Tx { sequence: 1000, version: 1, ..Tx::default() },
        Tx { sequence: 999, other_sequence: Some(1000), ..Tx::default() },
    ] {
        assert_execution_rejection(spend("Right(@SIG1)", tx));
    }
}
