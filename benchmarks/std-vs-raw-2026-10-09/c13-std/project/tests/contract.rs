mod common;
use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/fee_bump_policy.simf");
const PARAMS: &[(&str, &str)] = &[("SIGNER_KEY", "@PK1")];
const WITNESS: &[(&str, &str)] = &[("SIGNATURE", "@SIG1")];

#[test]
fn accepted_at_minimum_lock_with_valid_signature() {
    let result = evaluate(SOURCE, PARAMS, WITNESS, Tx { locktime: 1_734_967_235, ..Tx::default() });
    assert!(result.is_ok(), "{result:?}");
}

#[test]
fn accepted_above_minimum_lock_with_valid_signature() {
    let result = evaluate(SOURCE, PARAMS, WITNESS, Tx { locktime: 1_734_967_236, ..Tx::default() });
    assert!(result.is_ok(), "{result:?}");
}

#[test]
fn rejects_lock_below_minimum() {
    let result = evaluate(SOURCE, PARAMS, WITNESS, Tx { locktime: 1_734_967_234, ..Tx::default() });
    let error = result.unwrap_err();
    assert_eq!(error.stage, "execution", "{error:?}");
}

#[test]
fn rejects_invalid_signature_for_supplied_signer_key() {
    let params = [("SIGNER_KEY", "0x9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964")];
    let result = evaluate(SOURCE, &params, &[("SIGNATURE", "@INVALID")], Tx { locktime: 1_734_967_235, ..Tx::default() });
    let error = result.unwrap_err();
    assert_eq!(error.stage, "execution", "{error:?}");
}

#[test]
fn rejects_invalid_signature() {
    let result = evaluate(SOURCE, PARAMS, &[("SIGNATURE", "@INVALID")], Tx { locktime: 1_734_967_235, ..Tx::default() });
    let error = result.unwrap_err();
    assert_eq!(error.stage, "execution", "{error:?}");
}

#[test]
fn full_signature_digest_rejects_output_amount_change() {
    let result = evaluate(SOURCE, PARAMS, WITNESS, Tx { locktime: 1_734_967_235, mutate_output_after_signing: true, ..Tx::default() });
    let error = result.unwrap_err();
    assert_eq!(error.stage, "execution", "{error:?}");
}
