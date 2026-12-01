mod common;
use common::{Input, Output, Spend, Tx};
use simplex::simplicityhl::elements::{Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");

// Deployment parameters used by every test.
const START_TIME: u32 = 1_700_000_000;
const EXPIRY_TIME: u32 = 1_800_000_000;
const COLLATERAL_PER: u64 = 1_000;
const SETTLEMENT_PER: u64 = 2_000;

// Asset identifiers (each repeated byte).
const COLL: u8 = 0xc1;
const SETTLE: u8 = 0xc2;
const OPT: u8 = 0xc3;
const GR: u8 = 0xc4;
const OPT_TOKEN: u8 = 0xc5;
const GR_TOKEN: u8 = 0xc6;
const OTHER: u8 = 0xee;

fn h(byte: u8) -> String {
    format!("0x{}", hex::encode([byte; 32]))
}

fn zero() -> String {
    h(0)
}

// Covenant script shared by all covenant inputs and outputs.
fn cov() -> Vec<u8> {
    vec![0x51]
}

fn other_script() -> Vec<u8> {
    vec![0x52]
}

// OP_RETURN script: a burn output.
fn burn() -> Vec<u8> {
    vec![0x6a]
}

fn input(asset: u8, amount: u64) -> Input {
    Input { asset: [asset; 32], amount, script: cov(), ..Default::default() }
}

fn output(asset: u8, amount: u64, script: Vec<u8>) -> Output {
    Output { asset: [asset; 32], amount, script }
}

fn burn_out(asset: u8, amount: u64) -> Output {
    output(asset, amount, burn())
}

fn tx(inputs: Vec<Input>, outputs: Vec<Output>, locktime: u32) -> Tx {
    Tx { inputs, outputs, locktime, ..Default::default() }
}

fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
        .param("START_TIME", &START_TIME.to_string())
        .param("EXPIRY_TIME", &EXPIRY_TIME.to_string())
        .param("COLLATERAL_ASSET_ID", &h(COLL))
        .param("SETTLEMENT_ASSET_ID", &h(SETTLE))
        .param("OPTION_ASSET_ID", &h(OPT))
        .param("GRANTOR_ASSET_ID", &h(GR))
        .param("OPTION_TOKEN_ID", &h(OPT_TOKEN))
        .param("GRANTOR_TOKEN_ID", &h(GR_TOKEN))
        .param("COLLATERAL_PER_CONTRACT", &COLLATERAL_PER.to_string())
        .param("SETTLEMENT_PER_CONTRACT", &SETTLEMENT_PER.to_string())
}

fn ok(branch: String, t: Tx) {
    spend().witness("BRANCH", &branch).tx(t).accepts();
}

fn bad(branch: String, t: Tx) {
    spend().witness("BRANCH", &branch).tx(t).rejects();
}

// Branch witnesses.
fn funding_w(expected_settlement: u64) -> String {
    let z = zero();
    format!("Left(Left(({expected_settlement}, {z}, {z}, {z}, {z}, {z}, {z}, {z}, {z})))")
}

fn exercise_w(change: bool, n: u64, c: u64, s: u64) -> String {
    format!("Left(Right(Left(({change}, {n}, {c}, {s}))))")
}

fn settlement_w(change: bool, n: u64, s: u64) -> String {
    format!("Left(Right(Right(({change}, {n}, {s}))))")
}

fn expiry_w(change: bool, n: u64, w: u64) -> String {
    format!("Right(Left(({change}, {n}, {w})))")
}

fn cancel_w(change: bool, n: u64, w: u64) -> String {
    format!("Right(Right(({change}, {n}, {w})))")
}

// Funding: input/output 0 option token, 1 grantor token, 2 collateral, 3 option, 4 grantor.
// Covenant inputs and outputs 0..2 share one script. Issuance on inputs 0 and 1 is n.
fn funding_tx(n: u64, c: u64) -> Tx {
    tx(
        vec![
            Input { issuance: Some(n), ..input(OPT_TOKEN, 1) },
            Input { issuance: Some(n), ..input(GR_TOKEN, 1) },
        ],
        vec![
            output(OPT_TOKEN, 1, cov()),
            output(GR_TOKEN, 1, cov()),
            output(COLL, c, cov()),
            output(OPT, n, other_script()),
            output(GR, n, other_script()),
        ],
        0,
    )
}

// ---------- Funding ----------

#[test]
fn funding_accepts_at_index_0() {
    ok(funding_w(4_000), funding_tx(2, 2_000));
}

#[test]
fn funding_accepts_at_index_1() {
    let t = Tx { index: 1, ..funding_tx(2, 2_000) };
    ok(funding_w(4_000), t);
}

#[test]
fn funding_accepts_unconstrained_output_scripts_3_and_4() {
    let mut t = funding_tx(2, 2_000);
    t.outputs[3].script = vec![0x53];
    t.outputs[4].script = vec![0x54];
    ok(funding_w(4_000), t);
}

#[test]
fn funding_rejects_index_2() {
    let mut t = funding_tx(2, 2_000);
    t.inputs.push(input(COLL, 1_000));
    t.index = 2;
    bad(funding_w(4_000), t);
}

#[test]
fn funding_rejects_collateral_not_exact_multiple() {
    bad(funding_w(4_000), funding_tx(2, 1_500));
}

#[test]
fn funding_rejects_settlement_not_exact_multiple() {
    bad(funding_w(3_000), funding_tx(2, 2_000));
}

#[test]
fn funding_rejects_settlement_too_large() {
    bad(funding_w(6_000), funding_tx(2, 2_000));
}

#[test]
fn funding_rejects_issuance_mismatch() {
    let mut t = funding_tx(2, 2_000);
    t.inputs[1].issuance = Some(3);
    bad(funding_w(4_000), t);
}

#[test]
fn funding_rejects_missing_issuance() {
    let mut t = funding_tx(2, 2_000);
    t.inputs[0].issuance = None;
    bad(funding_w(4_000), t);
}

#[test]
fn funding_rejects_option_token_amount_two() {
    let mut t = funding_tx(2, 2_000);
    t.inputs[0].amount = 2;
    bad(funding_w(4_000), t);
}

#[test]
fn funding_rejects_wrong_input_token_asset() {
    let mut t = funding_tx(2, 2_000);
    t.inputs[0].asset = [GR_TOKEN; 32];
    bad(funding_w(4_000), t);
}

#[test]
fn funding_rejects_wrong_output_token_script() {
    let mut t = funding_tx(2, 2_000);
    t.outputs[0].script = other_script();
    bad(funding_w(4_000), t);
}

#[test]
fn funding_rejects_collateral_output_script_mismatch() {
    let mut t = funding_tx(2, 2_000);
    t.outputs[2].script = other_script();
    bad(funding_w(4_000), t);
}

#[test]
fn funding_rejects_wrong_collateral_asset() {
    let mut t = funding_tx(2, 2_000);
    t.outputs[2].asset = [OTHER; 32];
    bad(funding_w(4_000), t);
}

#[test]
fn funding_rejects_option_amount_mismatch() {
    let mut t = funding_tx(2, 2_000);
    t.outputs[3].amount = 1;
    bad(funding_w(4_000), t);
}

#[test]
fn funding_rejects_grantor_asset_mismatch() {
    let mut t = funding_tx(2, 2_000);
    t.outputs[4].asset = [OPT; 32];
    bad(funding_w(4_000), t);
}

fn confidential_input0_asset(_tx: &mut Transaction, utxos: &mut Vec<ElementsUtxo>) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    utxos[0].asset = confidential::Asset::from_commitment(&hex::decode(format!("0a{x}")).unwrap()).unwrap();
}

fn confidential_input0_asset_and_value(_tx: &mut Transaction, utxos: &mut Vec<ElementsUtxo>) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    utxos[0].asset = confidential::Asset::from_commitment(&hex::decode(format!("0a{x}")).unwrap()).unwrap();
    utxos[0].value = confidential::Value::from_commitment(&hex::decode(format!("08{x}")).unwrap()).unwrap();
}

#[test]
fn funding_rejects_confidential_asset_with_explicit_amount() {
    let mut t = funding_tx(2, 2_000);
    t.edit = Some(confidential_input0_asset);
    bad(funding_w(4_000), t);
}

#[test]
fn funding_rejects_confidential_commitment_not_matching_token() {
    // Blinding factors are zero, so the constructed point is hash_to_curve(OPT_TOKEN). The
    // committed generator point is unrelated, so the comparison must fail.
    let mut t = funding_tx(2, 2_000);
    t.edit = Some(confidential_input0_asset_and_value);
    bad(funding_w(4_000), t);
}

// ---------- Cancellation (collateral + option + grantor burn) ----------

#[test]
fn cancel_change_accepts() {
    ok(cancel_w(true, 1, 1_000), tx(vec![input(COLL, 2_000)], vec![output(COLL, 1_000, cov()), burn_out(OPT, 1), burn_out(GR, 1)], 0));
}

#[test]
fn cancel_change_zero_remaining_accepts() {
    ok(cancel_w(true, 2, 2_000), tx(vec![input(COLL, 2_000)], vec![output(COLL, 0, cov()), burn_out(OPT, 2), burn_out(GR, 2)], 0));
}

#[test]
fn cancel_no_change_accepts() {
    ok(cancel_w(false, 1, 1_000), tx(vec![input(COLL, 1_000)], vec![burn_out(OPT, 1), burn_out(GR, 1)], 0));
}

#[test]
fn cancel_ignores_input_asset_identity() {
    // The withdrawal helper does not compare the input asset with the nominal asset.
    ok(cancel_w(false, 1, 1_000), tx(vec![input(OTHER, 1_000)], vec![burn_out(OPT, 1), burn_out(GR, 1)], 0));
}

#[test]
fn cancel_rejects_wrong_change_amount() {
    bad(cancel_w(true, 1, 1_000), tx(vec![input(COLL, 2_000)], vec![output(COLL, 999, cov()), burn_out(OPT, 1), burn_out(GR, 1)], 0));
}

#[test]
fn cancel_rejects_change_script_mismatch() {
    bad(cancel_w(true, 1, 1_000), tx(vec![input(COLL, 2_000)], vec![output(COLL, 1_000, other_script()), burn_out(OPT, 1), burn_out(GR, 1)], 0));
}

#[test]
fn cancel_rejects_no_change_amount_mismatch() {
    bad(cancel_w(false, 1, 999), tx(vec![input(COLL, 1_000)], vec![burn_out(OPT, 1), burn_out(GR, 1)], 0));
}

#[test]
fn cancel_rejects_borrow_on_change() {
    bad(cancel_w(true, 3, 3_000), tx(vec![input(COLL, 2_000)], vec![output(COLL, 0, cov()), burn_out(OPT, 3), burn_out(GR, 3)], 0));
}

#[test]
fn cancel_rejects_borrow_even_when_output_holds_wrapped_difference() {
    // 2000 - 3000 wraps to u64::MAX - 999. Only the borrow check can reject this output.
    let wrapped = u64::MAX - 999;
    bad(cancel_w(true, 3, 3_000), tx(vec![input(COLL, 2_000)], vec![output(COLL, wrapped, cov()), burn_out(OPT, 3), burn_out(GR, 3)], 0));
}

#[test]
fn cancel_rejects_collateral_not_exact_multiple() {
    bad(cancel_w(true, 1, 1_500), tx(vec![input(COLL, 2_000)], vec![output(COLL, 500, cov()), burn_out(OPT, 1), burn_out(GR, 1)], 0));
}

#[test]
fn cancel_rejects_contract_count_mismatch() {
    bad(cancel_w(false, 2, 1_000), tx(vec![input(COLL, 1_000)], vec![burn_out(OPT, 2), burn_out(GR, 2)], 0));
}

#[test]
fn cancel_rejects_missing_option_burn() {
    bad(cancel_w(false, 1, 1_000), tx(vec![input(COLL, 1_000)], vec![output(OPT, 1, cov()), burn_out(GR, 1)], 0));
}

#[test]
fn cancel_rejects_grantor_output_not_burn() {
    bad(cancel_w(false, 1, 1_000), tx(vec![input(COLL, 1_000)], vec![burn_out(OPT, 1), output(GR, 1, cov())], 0));
}

#[test]
fn cancel_rejects_wrong_option_burn_asset() {
    bad(cancel_w(false, 1, 1_000), tx(vec![input(COLL, 1_000)], vec![burn_out(COLL, 1), burn_out(GR, 1)], 0));
}

#[test]
fn cancel_rejects_execution_at_input_1() {
    let mut t = tx(vec![input(COLL, 2_000), input(OTHER, 1_000)], vec![output(COLL, 1_000, cov()), burn_out(OPT, 1), burn_out(GR, 1)], 0);
    t.index = 1;
    bad(cancel_w(true, 1, 1_000), t);
}

// ---------- Exercise (time lock START) ----------

#[test]
fn exercise_change_accepts_at_start() {
    ok(exercise_w(true, 1, 1_000, 2_000), tx(vec![input(COLL, 2_000)], vec![output(COLL, 1_000, cov()), burn_out(OPT, 1), output(SETTLE, 2_000, cov())], START_TIME));
}

#[test]
fn exercise_no_change_accepts_at_start() {
    ok(exercise_w(false, 1, 1_000, 2_000), tx(vec![input(COLL, 1_000)], vec![burn_out(OPT, 1), output(SETTLE, 2_000, cov())], START_TIME));
}

#[test]
fn exercise_accepts_after_expiry_time_no_upper_bound() {
    ok(exercise_w(true, 1, 1_000, 2_000), tx(vec![input(COLL, 2_000)], vec![output(COLL, 1_000, cov()), burn_out(OPT, 1), output(SETTLE, 2_000, cov())], EXPIRY_TIME + 1_000));
}

#[test]
fn exercise_rejects_before_start() {
    bad(exercise_w(true, 1, 1_000, 2_000), tx(vec![input(COLL, 2_000)], vec![output(COLL, 1_000, cov()), burn_out(OPT, 1), output(SETTLE, 2_000, cov())], START_TIME - 1));
}

#[test]
fn exercise_rejects_final_sequence() {
    let mut t = tx(vec![input(COLL, 2_000)], vec![output(COLL, 1_000, cov()), burn_out(OPT, 1), output(SETTLE, 2_000, cov())], START_TIME);
    t.inputs[0].sequence = 0xffff_ffff;
    bad(exercise_w(true, 1, 1_000, 2_000), t);
}

#[test]
fn exercise_rejects_settlement_not_exact_multiple() {
    bad(exercise_w(true, 1, 1_000, 1_999), tx(vec![input(COLL, 2_000)], vec![output(COLL, 1_000, cov()), burn_out(OPT, 1), output(SETTLE, 1_999, cov())], START_TIME));
}

#[test]
fn exercise_rejects_collateral_not_exact_multiple() {
    bad(exercise_w(true, 1, 1_500, 2_000), tx(vec![input(COLL, 2_000)], vec![output(COLL, 500, cov()), burn_out(OPT, 1), output(SETTLE, 2_000, cov())], START_TIME));
}

#[test]
fn exercise_rejects_settlement_script_mismatch() {
    bad(exercise_w(true, 1, 1_000, 2_000), tx(vec![input(COLL, 2_000)], vec![output(COLL, 1_000, cov()), burn_out(OPT, 1), output(SETTLE, 2_000, other_script())], START_TIME));
}

#[test]
fn exercise_rejects_option_burn_amount_mismatch() {
    bad(exercise_w(true, 1, 1_000, 2_000), tx(vec![input(COLL, 2_000)], vec![output(COLL, 1_000, cov()), burn_out(OPT, 2), output(SETTLE, 2_000, cov())], START_TIME));
}

#[test]
fn exercise_no_change_rejects_wrong_settlement_asset() {
    bad(exercise_w(false, 1, 1_000, 2_000), tx(vec![input(COLL, 1_000)], vec![burn_out(OPT, 1), output(OTHER, 2_000, cov())], START_TIME));
}

// ---------- Settlement claim (time lock START) ----------

#[test]
fn settlement_change_accepts_at_start() {
    ok(settlement_w(true, 1, 2_000), tx(vec![input(SETTLE, 4_000)], vec![output(SETTLE, 2_000, cov()), burn_out(GR, 1)], START_TIME));
}

#[test]
fn settlement_no_change_accepts_at_start() {
    ok(settlement_w(false, 2, 4_000), tx(vec![input(SETTLE, 4_000)], vec![burn_out(GR, 2)], START_TIME));
}

#[test]
fn settlement_accepts_after_expiry_time_no_upper_bound() {
    ok(settlement_w(false, 2, 4_000), tx(vec![input(SETTLE, 4_000)], vec![burn_out(GR, 2)], EXPIRY_TIME + 1));
}

#[test]
fn settlement_rejects_before_start() {
    bad(settlement_w(false, 2, 4_000), tx(vec![input(SETTLE, 4_000)], vec![burn_out(GR, 2)], START_TIME - 1));
}

#[test]
fn settlement_rejects_not_exact_multiple() {
    bad(settlement_w(false, 1, 3_000), tx(vec![input(SETTLE, 3_000)], vec![burn_out(GR, 1)], START_TIME));
}

#[test]
fn settlement_rejects_grantor_burn_amount_mismatch() {
    bad(settlement_w(true, 1, 2_000), tx(vec![input(SETTLE, 4_000)], vec![output(SETTLE, 2_000, cov()), burn_out(GR, 2)], START_TIME));
}

#[test]
fn settlement_rejects_change_amount_mismatch() {
    bad(settlement_w(true, 1, 2_000), tx(vec![input(SETTLE, 4_000)], vec![output(SETTLE, 1_999, cov()), burn_out(GR, 1)], START_TIME));
}

#[test]
fn settlement_rejects_no_change_with_nonburn_grantor() {
    bad(settlement_w(false, 2, 4_000), tx(vec![input(SETTLE, 4_000)], vec![output(GR, 2, cov())], START_TIME));
}

// ---------- Expiry reclaim (time lock EXPIRY) ----------

#[test]
fn expiry_change_accepts_at_expiry() {
    ok(expiry_w(true, 1, 1_000), tx(vec![input(COLL, 2_000)], vec![output(COLL, 1_000, cov()), burn_out(GR, 1)], EXPIRY_TIME));
}

#[test]
fn expiry_no_change_accepts_at_expiry() {
    ok(expiry_w(false, 1, 1_000), tx(vec![input(COLL, 1_000)], vec![burn_out(GR, 1)], EXPIRY_TIME));
}

#[test]
fn expiry_accepts_after_expiry_no_upper_bound() {
    ok(expiry_w(false, 1, 1_000), tx(vec![input(COLL, 1_000)], vec![burn_out(GR, 1)], EXPIRY_TIME + 5_000));
}

#[test]
fn expiry_rejects_before_expiry_even_after_start() {
    bad(expiry_w(false, 1, 1_000), tx(vec![input(COLL, 1_000)], vec![burn_out(GR, 1)], EXPIRY_TIME - 1));
}

#[test]
fn expiry_rejects_wrong_burn_asset() {
    bad(expiry_w(false, 1, 1_000), tx(vec![input(COLL, 1_000)], vec![burn_out(OPT, 1)], EXPIRY_TIME));
}

#[test]
fn expiry_rejects_collateral_ratio_mismatch() {
    bad(expiry_w(false, 2, 1_000), tx(vec![input(COLL, 1_000)], vec![burn_out(GR, 2)], EXPIRY_TIME));
}

#[test]
fn expiry_rejects_change_amount_mismatch() {
    bad(expiry_w(true, 1, 1_000), tx(vec![input(COLL, 2_000)], vec![output(COLL, 999, cov()), burn_out(GR, 1)], EXPIRY_TIME));
}
