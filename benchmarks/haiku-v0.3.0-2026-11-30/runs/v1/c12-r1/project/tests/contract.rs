mod common;
use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
const TARGET: &str = "0xae3d019b30529c6044d2b3d7ee2e0ee5db51a7f05ed5db8f089cd5d455f1fc5d";

/// Test-only smoke variant: the target literal is replaced by the in-program digest itself,
/// so the final assertion is trivially true. It exercises the accepting execution path of the
/// same commitment chain in the fixture environment. It is NOT the requested policy.
fn self_referential_variant() -> String {
    assert!(SOURCE.contains(TARGET), "target literal missing from source");
    SOURCE.replace(TARGET, "digest")
}

#[test]
fn source_pins_the_requested_target_literal() {
    assert!(SOURCE.contains(TARGET));
    assert_eq!(SOURCE.matches("0x").count(), 1, "exactly one hex literal expected");
}

#[test]
fn production_literal_rejects_fixture_transaction() {
    // The fixture transaction's commitment is not the requested literal (no preimage is known).
    let err = evaluate(SOURCE, &[], &[], Tx::default()).unwrap_err();
    assert_eq!(err.stage, "execution", "unexpected failure: {err:?}");
}

#[test]
fn production_literal_rejects_each_altered_transaction_field() {
    let cases = [
        ("version 1", Tx { version: 1, ..Tx::default() }),
        ("version 3", Tx { version: 3, ..Tx::default() }),
        ("nonzero locktime", Tx { locktime: 500_000, ..Tx::default() }),
        ("final sequence", Tx { sequence: 0xffff_ffff, ..Tx::default() }),
        ("zero sequence", Tx { sequence: 0, ..Tx::default() }),
        ("second input", Tx { other_sequence: Some(0), ..Tx::default() }),
        ("output mutated after signing", Tx { mutate_output_after_signing: true, ..Tx::default() }),
    ];
    for (name, tx) in cases {
        let err = evaluate(SOURCE, &[], &[], tx).unwrap_err();
        assert_eq!(err.stage, "execution", "{name}: unexpected failure: {err:?}");
    }
}

#[test]
fn self_referential_variant_compiles_and_accepts_fixture_transaction() {
    // Smoke test of the accepting path only; see self_referential_variant().
    let variant = self_referential_variant();
    let result = evaluate(&variant, &[], &[], Tx::default());
    assert!(result.is_ok(), "smoke variant rejected: {result:?}");
}

#[test]
fn self_referential_variant_is_not_a_policy_test() {
    // The variant has no literal to match, so it accepts any transaction whose jets evaluate.
    // This documents that the smoke variant cannot substitute for the policy tests above.
    let variant = self_referential_variant();
    assert!(evaluate(&variant, &[], &[], Tx { version: 1, ..Tx::default() }).is_ok());
}
