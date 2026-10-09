mod common;
use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
const ARGS: &[(&str, &str)] = &[
    ("INHERITOR_KEY", "@PK1"),
    ("COLD_KEY", "@PK2"),
    ("HOT_KEY", "@PK3"),
];

fn spend(path: &str) -> [(&'static str, String); 1] {
    [("SPEND", path.to_string())]
}
fn assert_execution_reject(path: &str, tx: Tx) {
    let witness = spend(path);
    let error = evaluate(SOURCE, ARGS, &[("SPEND", &witness[0].1)], tx).unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected fixture failure: {error:?}");
}

#[test]
fn cold_key_can_spend_without_a_delay() {
    let witness = spend("Left(@SIG2)");
    assert!(evaluate(SOURCE, ARGS, &[("SPEND", &witness[0].1)], Tx::default()).is_ok());
}

#[test]
fn cold_key_spend_is_not_blocked_by_disabled_sequence_or_old_version() {
    let witness = spend("Left(@SIG2)");
    let tx = Tx { sequence: 0x8000_0000, version: 1, ..Tx::default() };
    assert!(evaluate(SOURCE, ARGS, &[("SPEND", &witness[0].1)], tx).is_ok());
}

#[test]
fn inheritor_accepts_at_and_above_relative_delay() {
    for sequence in [25_920, 25_921] {
        let witness = spend("Right(Left(@SIG1))");
        let tx = Tx { sequence, ..Tx::default() };
        assert!(evaluate(SOURCE, ARGS, &[("SPEND", &witness[0].1)], tx).is_ok());
    }
}

#[test]
fn inheritor_rejects_below_delay_disabled_time_based_and_old_version() {
    for tx in [
        Tx { sequence: 25_919, ..Tx::default() },
        Tx { sequence: 0x8000_0000 | 25_920, ..Tx::default() },
        Tx { sequence: 0x0040_0000 | 25_920, ..Tx::default() },
        Tx { sequence: 25_920, version: 1, ..Tx::default() },
    ] {
        assert_execution_reject("Right(Left(@SIG1))", tx);
    }
}

#[test]
fn hot_key_accepts_same_contract_output_zero_and_fee_output_one() {
    let witness = spend("Right(Right(@SIG3))");
    let tx = Tx { num_outputs: 2, output1_is_fee: true, ..Tx::default() };
    assert!(evaluate(SOURCE, ARGS, &[("SPEND", &witness[0].1)], tx).is_ok());
}

#[test]
fn hot_key_rejects_wrong_output_count_changed_contract_or_nonfee_output_one() {
    assert_execution_reject("Right(Right(@SIG3))", Tx { num_outputs: 1, ..Tx::default() });
    assert_execution_reject("Right(Right(@SIG3))", Tx { num_outputs: 3, ..Tx::default() });
    assert_execution_reject("Right(Right(@SIG3))", Tx { num_outputs: 2, output0_matches: false, ..Tx::default() });
    assert_execution_reject("Right(Right(@SIG3))", Tx { num_outputs: 2, output1_is_fee: false, ..Tx::default() });
}
