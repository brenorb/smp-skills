mod common;
use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
const PARAMETERS: [(&str, &str); 3] = [
    ("SENDER", "@PK1"),
    ("RECIPIENT", "@PK2"),
    ("ESCROW", "@PK3"),
];

fn agreement(mask: u8, invalid_slot: Option<usize>) -> String {
    let signatures: Vec<String> = (0..3)
        .map(|slot| {
            if mask & (1 << slot) == 0 {
                "None".to_string()
            } else if invalid_slot == Some(slot) {
                "Some(@INVALID)".to_string()
            } else {
                format!("Some(@SIG{})", slot + 1)
            }
        })
        .collect();
    format!("Left(({}, {}, {}))", signatures[0], signatures[1], signatures[2])
}

fn assert_execution_rejection(witness: &str, tx: Tx) {
    let error = evaluate(SOURCE, &PARAMETERS, &[("SPEND", witness)], tx).unwrap_err();
    assert_eq!(error.stage, "execution", "unexpected fixture failure: {error:?}");
}

#[test]
fn every_exactly_two_signature_pair_is_immediately_accepted() {
    for mask in 0u8..8 {
        if mask.count_ones() == 2 {
            let witness = agreement(mask, None);
            assert!(
                evaluate(SOURCE, &PARAMETERS, &[("SPEND", &witness)], Tx::default()).is_ok(),
                "two-signature mask {mask:03b} should pass immediately"
            );
        }
    }
}

#[test]
fn all_other_presence_subsets_and_invalid_present_signatures_are_rejected() {
    for mask in 0u8..8 {
        if mask.count_ones() != 2 {
            let witness = agreement(mask, None);
            assert_execution_rejection(&witness, Tx::default());
        }
        for slot in 0..3 {
            if mask & (1 << slot) != 0 {
                let witness = agreement(mask, Some(slot));
                assert_execution_rejection(&witness, Tx::default());
            }
        }
    }
}

#[test]
fn refund_accepts_sender_after_at_least_one_thousand_block_sequence() {
    for sequence in [1000, 1001] {
        assert!(evaluate(
            SOURCE,
            &PARAMETERS,
            &[("SPEND", "Right(@SIG1)")],
            Tx { sequence, ..Tx::default() },
        ).is_ok());
    }
}

#[test]
fn refund_rejects_short_disabled_time_based_old_version_and_other_input_delays() {
    let cases = [
        ("below delay", Tx { sequence: 999, ..Tx::default() }),
        ("disabled sequence", Tx { sequence: 0x80000000, ..Tx::default() }),
        ("time-based sequence", Tx { sequence: 0x004003e8, ..Tx::default() }),
        ("old transaction version", Tx { sequence: 1000, version: 1, ..Tx::default() }),
        (
            "another input's delay does not count",
            Tx { sequence: 999, other_sequence: Some(2000), ..Tx::default() },
        ),
    ];
    for (label, tx) in cases {
        let error = evaluate(SOURCE, &PARAMETERS, &[("SPEND", "Right(@SIG1)")], tx)
            .unwrap_err();
        assert_eq!(error.stage, "execution", "{label}: {error:?}");
    }
}

#[test]
fn escrow_key_cannot_spend_alone_on_either_path() {
    assert_execution_rejection(&agreement(0b100, None), Tx::default());
    assert_execution_rejection("Right(@SIG3)", Tx { sequence: 1000, ..Tx::default() });
}
