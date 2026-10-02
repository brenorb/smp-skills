mod common;

use common::{evaluate, Failure, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
const PARAMETERS: [(&str, &str); 3] = [
    ("KEY_1", "@PK1"),
    ("KEY_2", "@PK2"),
    ("KEY_3", "@PK3"),
];

fn spend(signatures: [&str; 3]) -> Result<(), Failure> {
    evaluate(
        SOURCE,
        &PARAMETERS,
        &[
            ("SIGNATURE_1", signatures[0]),
            ("SIGNATURE_2", signatures[1]),
            ("SIGNATURE_3", signatures[2]),
        ],
        Tx::default(),
    )
}

#[test]
fn accepts_each_pair_and_rejects_every_other_presence_subset() {
    for mask in 0u8..8 {
        let supplied = [
            if mask & 1 != 0 { "Some(@SIG1)" } else { "None" },
            if mask & 2 != 0 { "Some(@SIG2)" } else { "None" },
            if mask & 4 != 0 { "Some(@SIG3)" } else { "None" },
        ];
        let count = mask.count_ones();
        let result = spend(supplied);
        if count == 2 {
            assert!(result.is_ok(), "two-signature subset {mask:03b} rejected: {result:?}");
        } else {
            let failure = result.expect_err(&format!("subset {mask:03b} should reject"));
            assert_eq!(failure.stage, "execution", "wrong rejection stage: {failure:?}");
        }
    }
}

#[test]
fn rejects_an_invalid_signature_even_when_two_others_are_valid() {
    for invalid_slot in 0..3 {
        let mut supplied = ["Some(@SIG1)", "Some(@SIG2)", "Some(@SIG3)"];
        supplied[invalid_slot] = "Some(@INVALID)";
        let failure = spend(supplied).expect_err("invalid supplied signature must reject");
        assert_eq!(failure.stage, "execution", "wrong rejection stage: {failure:?}");
    }
}

#[test]
fn rejects_one_valid_signature_plus_one_invalid_signature() {
    let failure = spend(["Some(@SIG1)", "Some(@INVALID)", "None"])
        .expect_err("invalid supplied signature must reject even at the exact count");
    assert_eq!(failure.stage, "execution", "wrong rejection stage: {failure:?}");
}
