mod common;

use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
const PARAMETERS: [(&str, &str); 3] = [
    ("KEY_1", "@PK1"),
    ("KEY_2", "@PK2"),
    ("KEY_3", "@PK3"),
];

fn assert_execution_rejection(witnesses: &[(&str, &str)]) {
    let failure = evaluate(SOURCE, &PARAMETERS, witnesses, Tx::default()).unwrap_err();
    assert_eq!(failure.stage, "execution", "unexpected failure: {failure:?}");
}

#[test]
fn every_signature_presence_subset_obeys_exactly_two() {
    for mask in 0u8..8 {
        let slots = ["SIGNATURE_1", "SIGNATURE_2", "SIGNATURE_3"];
        let signatures = ["@SIG1", "@SIG2", "@SIG3"];
        let mut witness_values = Vec::new();
        let mut count = 0;
        for i in 0..3 {
            let value = if mask & (1 << i) != 0 {
                count += 1;
                format!("Some({})", signatures[i])
            } else {
                "None".to_string()
            };
            witness_values.push((slots[i], value));
        }
        let witnesses: Vec<_> = witness_values
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect();
        let result = evaluate(SOURCE, &PARAMETERS, &witnesses, Tx::default());
        if count == 2 {
            assert!(result.is_ok(), "two valid signatures rejected for mask {mask}: {result:?}");
        } else {
            let failure = result.expect_err("a count other than two must reject");
            assert_eq!(failure.stage, "execution", "unexpected failure: {failure:?}");
        }
    }
}

#[test]
fn every_present_signature_must_be_valid() {
    for invalid_slot in 0..3 {
        let values = ["Some(@SIG1)", "Some(@SIG2)", "Some(@SIG3)"];
        let mut witnesses = [
            ("SIGNATURE_1", values[0]),
            ("SIGNATURE_2", values[1]),
            ("SIGNATURE_3", values[2]),
        ];
        witnesses[invalid_slot].1 = "Some(@INVALID)";
        assert_execution_rejection(&witnesses);
    }
}

#[test]
fn invalid_extra_signature_rejects_even_when_two_others_are_valid() {
    assert_execution_rejection(&[
        ("SIGNATURE_1", "Some(@SIG1)"),
        ("SIGNATURE_2", "Some(@SIG2)"),
        ("SIGNATURE_3", "Some(@INVALID)"),
    ]);
}
