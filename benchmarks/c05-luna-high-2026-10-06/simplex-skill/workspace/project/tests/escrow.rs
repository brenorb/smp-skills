mod common;

use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/escrow.simf");
const PARAMETERS: [(&str, &str); 3] = [
    ("SENDER", "@PK1"),
    ("RECIPIENT", "@PK2"),
    ("ESCROW", "@PK3"),
];

fn spend(witness: &str, tx: Tx) -> Result<(), common::Failure> {
    evaluate(SOURCE, &PARAMETERS, &[("SPEND", witness)], tx)
}

fn rejected_at_execution(witness: &str, tx: Tx) {
    let error = spend(witness, tx).expect_err("contract should reject this spend");
    assert_eq!(error.stage, "execution", "unexpected fixture failure: {error:?}");
}

#[test]
fn each_pair_can_spend_and_all_other_signature_counts_fail() {
    let accepted = [
        "Left((Some(@SIG1), Some(@SIG2), None))",
        "Left((Some(@SIG1), None, Some(@SIG3)))",
        "Left((None, Some(@SIG2), Some(@SIG3)))",
    ];
    for witness in accepted {
        assert!(spend(witness, Tx::default()).is_ok(), "{witness}");
    }

    let rejected = [
        "Left((None, None, None))",
        "Left((Some(@SIG1), None, None))",
        "Left((None, Some(@SIG2), None))",
        "Left((None, None, Some(@SIG3)))",
        "Left((Some(@SIG1), Some(@SIG2), Some(@SIG3)))",
    ];
    for witness in rejected {
        rejected_at_execution(witness, Tx::default());
    }
}

#[test]
fn every_present_signature_must_be_valid_including_an_extra_signature() {
    for witness in [
        "Left((Some(@INVALID), Some(@SIG2), None))",
        "Left((Some(@SIG1), Some(@INVALID), None))",
        "Left((Some(@SIG1), None, Some(@INVALID)))",
        "Left((None, Some(@SIG2), Some(@INVALID)))",
        "Left((Some(@SIG1), Some(@SIG2), Some(@INVALID)))",
    ] {
        rejected_at_execution(witness, Tx::default());
    }
}

#[test]
fn sender_can_reclaim_at_or_after_one_thousand_blocks() {
    assert!(spend("Right(@SIG1)", Tx { sequence: 1000, ..Tx::default() }).is_ok());
    assert!(spend("Right(@SIG1)", Tx { sequence: 1001, ..Tx::default() }).is_ok());
}

#[test]
fn sender_refund_requires_its_own_signature_and_current_input_block_delay() {
    rejected_at_execution("Right(@SIG1)", Tx { sequence: 999, ..Tx::default() });
    rejected_at_execution("Right(@SIG2)", Tx { sequence: 1000, ..Tx::default() });
    rejected_at_execution("Right(@SIG3)", Tx { sequence: 1000, ..Tx::default() });
    rejected_at_execution("Right(@INVALID)", Tx { sequence: 1000, ..Tx::default() });
    rejected_at_execution("Right(@SIG1)", Tx { sequence: 0x800003e8, ..Tx::default() });
    rejected_at_execution("Right(@SIG1)", Tx { sequence: 0x004003e8, ..Tx::default() });
    rejected_at_execution("Right(@SIG1)", Tx { sequence: 1000, version: 1, ..Tx::default() });
    rejected_at_execution(
        "Right(@SIG1)",
        Tx { sequence: 999, other_sequence: Some(2000), ..Tx::default() },
    );
}

#[test]
fn cooperative_branch_is_available_immediately_and_after_the_delay() {
    let witness = "Left((None, Some(@SIG2), Some(@SIG3)))";
    assert!(spend(witness, Tx { sequence: 1, version: 1, ..Tx::default() }).is_ok());
    assert!(spend(witness, Tx { sequence: 1000, ..Tx::default() }).is_ok());
}
