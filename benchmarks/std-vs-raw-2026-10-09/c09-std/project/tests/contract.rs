mod common;
use common::{evaluate, Failure, Tx};

const SOURCE: &str = include_str!("../src/artifacts/simf/contract.simf");
const PARAMETERS: [(&str, &str); 3] = [
    ("INHERITOR_KEY", "@PK1"),
    ("COLD_KEY", "@PK2"),
    ("HOT_KEY", "@PK3"),
];

fn spend(path: &str, tx: Tx) -> Result<(), Failure> {
    evaluate(
        SOURCE,
        &PARAMETERS,
        &[("PATH", path)],
        tx,
    )
}

fn rejected_at_execution(result: Result<(), Failure>) {
    let failure = result.expect_err("spend unexpectedly succeeded");
    assert_eq!(failure.stage, "execution", "wrong failure stage: {failure:?}");
}

#[test]
fn inheritor_is_accepted_at_delay_and_rejected_before_it() {
    assert!(spend(
        "Left(@SIG1)",
        Tx { sequence: 25920, ..Tx::default() },
    ).is_ok());

    rejected_at_execution(spend(
        "Left(@SIG1)",
        Tx { sequence: 25919, ..Tx::default() },
    ));
}

#[test]
fn inheritor_delay_requires_block_units_enabled_sequence_and_version_two() {
    for tx in [
        Tx { sequence: 0x0040_0000 | 25920, ..Tx::default() },
        Tx { sequence: 0x8000_0000 | 25920, ..Tx::default() },
        Tx { sequence: 0, other_sequence: Some(25920), ..Tx::default() },
        Tx { sequence: 25920, version: 1, ..Tx::default() },
    ] {
        rejected_at_execution(spend("Left(@SIG1)", tx));
    }
}

#[test]
fn cold_key_can_spend_without_waiting() {
    assert!(spend(
        "Right(Left(@SIG2))",
        Tx { sequence: 0xffff_ffff, version: 1, ..Tx::default() },
    ).is_ok());
}

#[test]
fn hot_refresh_requires_same_script_two_outputs_and_fee_at_index_one() {
    assert!(spend("Right(Right(@SIG3))", Tx::default()).is_ok());

    rejected_at_execution(spend(
        "Right(Right(@SIG3))",
        Tx { output_count: 1, ..Tx::default() },
    ));
    rejected_at_execution(spend(
        "Right(Right(@SIG3))",
        Tx { output_count: 3, ..Tx::default() },
    ));
    rejected_at_execution(spend(
        "Right(Right(@SIG3))",
        Tx { wrong_output_script: true, ..Tx::default() },
    ));
    rejected_at_execution(spend(
        "Right(Right(@SIG3))",
        Tx { second_output_is_fee: false, ..Tx::default() },
    ));
}

#[test]
fn branches_reject_signatures_from_another_role_key() {
    rejected_at_execution(spend("Left(@SIG2)", Tx {
        sequence: 25920,
        ..Tx::default()
    }));
    rejected_at_execution(spend("Right(Left(@SIG1))", Tx::default()));
    rejected_at_execution(spend("Right(Right(@SIG2))", Tx::default()));
}
