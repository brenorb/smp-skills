mod common;

use common::{Input, Output, Spend, Tx};
use simplex::simplicityhl::elements::{Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");

// Asset identifiers (each byte repeated 32 times).
const COLL: u8 = 0xc0;
const SETTLE: u8 = 0x5e;
const OPT: u8 = 0x0b;
const GRANTOR: u8 = 0x6e;
const OPT_TOKEN: u8 = 0x07;
const GR_TOKEN: u8 = 0x08;
const OTHER_ASSET: u8 = 0x99;

const START: u32 = 1_700_000_000;
const EXPIRY: u32 = 1_800_000_000;
const COLL_PER: u64 = 1_000;
const SETTLE_PER: u64 = 5_000;

/// Script of the covenant UTXOs (the fixture does not bind it to the program).
fn covenant() -> Vec<u8> {
    vec![0x51]
}
/// OP_RETURN: a burn output.
fn burn() -> Vec<u8> {
    vec![0x6a]
}
fn other() -> Vec<u8> {
    vec![0x52]
}

fn asset_hex(byte: u8) -> String {
    format!("0x{}", hex::encode([byte; 32]))
}
fn zero() -> String {
    format!("0x{}", hex::encode([0u8; 32]))
}

fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
        .param("START_TIME", &START.to_string())
        .param("EXPIRY_TIME", &EXPIRY.to_string())
        .param("COLLATERAL_ASSET_ID", &asset_hex(COLL))
        .param("SETTLEMENT_ASSET_ID", &asset_hex(SETTLE))
        .param("OPTION_ASSET_ID", &asset_hex(OPT))
        .param("GRANTOR_ASSET_ID", &asset_hex(GRANTOR))
        .param("OPTION_REISSUANCE_TOKEN_ID", &asset_hex(OPT_TOKEN))
        .param("GRANTOR_REISSUANCE_TOKEN_ID", &asset_hex(GR_TOKEN))
        .param("COLLATERAL_PER_CONTRACT", &COLL_PER.to_string())
        .param("SETTLEMENT_PER_CONTRACT", &SETTLE_PER.to_string())
}

fn input(vout: u32, asset: u8, amount: u64, script: Vec<u8>) -> Input {
    Input { vout, asset: [asset; 32], amount, script, ..Default::default() }
}
fn output(asset: u8, amount: u64, script: Vec<u8>) -> Output {
    Output { asset: [asset; 32], amount, script }
}
fn tx(inputs: Vec<Input>, outputs: Vec<Output>, index: usize, locktime: u32) -> Tx {
    Tx { inputs, outputs, index, locktime, ..Default::default() }
}
fn with_edit(mut t: Tx, edit: fn(&mut Transaction, &mut Vec<ElementsUtxo>)) -> Tx {
    t.edit = Some(edit);
    t
}

// Branch witnesses. Selector: Left(Left)=Funding, Left(Right(Left))=Exercise,
// Left(Right(Right))=Settlement, Right(Left)=Expiry, Right(Right)=Cancellation.
fn funding_w(expected_settlement: u64) -> String {
    let z = zero();
    format!("Left(Left(({expected_settlement}, {z}, {z}, {z}, {z}, {z}, {z}, {z}, {z})))")
}
fn exercise_w(change: bool, n: u64, collateral: u64, settlement: u64) -> String {
    format!("Left(Right(Left(({change}, {n}, {collateral}, {settlement}))))")
}
fn settlement_w(change: bool, n: u64, settled: u64) -> String {
    format!("Left(Right(Right(({change}, {n}, {settled}))))")
}
fn expiry_w(change: bool, n: u64, collateral: u64) -> String {
    format!("Right(Left(({change}, {n}, {collateral})))")
}
fn cancel_w(change: bool, n: u64, collateral: u64) -> String {
    format!("Right(Right(({change}, {n}, {collateral})))")
}

// Confidential commitments (prefix 0a = asset, 08 = value) built as in references/testing.md.
fn commitment(prefix: &str) -> Vec<u8> {
    hex::decode(format!("{prefix}79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798"))
        .unwrap()
}
fn confidential_input_asset(_tx: &mut Transaction, utxos: &mut Vec<ElementsUtxo>) {
    utxos[0].asset = confidential::Asset::from_commitment(&commitment("0a")).unwrap();
}
fn confidential_input_value(_tx: &mut Transaction, utxos: &mut Vec<ElementsUtxo>) {
    utxos[0].value = confidential::Value::from_commitment(&commitment("08")).unwrap();
}
fn confidential_output0_asset(tx: &mut Transaction, _utxos: &mut Vec<ElementsUtxo>) {
    tx.output[0].asset = confidential::Asset::from_commitment(&commitment("0a")).unwrap();
}

// ---------------------------------------------------------------- Funding

/// Two issuance inputs (option, grantor reissuance tokens) issuing n each, with the
/// reissued tokens, the locked collateral, and explicit option and grantor outputs.
fn funding_tx(n: u64) -> Tx {
    tx(
        vec![
            Input { issuance: Some(n), ..input(0, OPT_TOKEN, 1, covenant()) },
            Input { issuance: Some(n), ..input(1, GR_TOKEN, 1, covenant()) },
        ],
        vec![
            output(OPT_TOKEN, 1, covenant()),
            output(GR_TOKEN, 1, covenant()),
            output(COLL, COLL_PER * n, covenant()),
            output(OPT, n, other()),
            output(GRANTOR, n, other()),
        ],
        0,
        0,
    )
}

#[test]
fn funding_accepts_at_index_0() {
    spend().witness("BRANCH", &funding_w(SETTLE_PER * 2)).tx(funding_tx(2)).accepts();
}

#[test]
fn funding_accepts_at_index_1() {
    spend().witness("BRANCH", &funding_w(SETTLE_PER * 2)).tx(Tx { index: 1, ..funding_tx(2) }).accepts();
}

#[test]
fn funding_accepts_zero_quantity() {
    spend().witness("BRANCH", &funding_w(0)).tx(funding_tx(0)).accepts();
}

#[test]
fn funding_accepts_unconstrained_output_scripts_3_and_4() {
    let mut t = funding_tx(2);
    t.outputs[3].script = vec![0x53];
    t.outputs[4].script = vec![0x54, 0x55];
    spend().witness("BRANCH", &funding_w(10_000)).tx(t).accepts();
}

#[test]
fn funding_rejects_wrong_expected_settlement() {
    spend().witness("BRANCH", &funding_w(9_999)).tx(funding_tx(2)).rejects();
    spend().witness("BRANCH", &funding_w(10_001)).tx(funding_tx(2)).rejects();
}

#[test]
fn funding_rejects_collateral_amount() {
    let mut t = funding_tx(2);
    t.outputs[2].amount = 1_999;
    spend().witness("BRANCH", &funding_w(10_000)).tx(t).rejects();
}

#[test]
fn funding_rejects_collateral_asset() {
    let mut t = funding_tx(2);
    t.outputs[2].asset = [OTHER_ASSET; 32];
    spend().witness("BRANCH", &funding_w(10_000)).tx(t).rejects();
}

#[test]
fn funding_rejects_mismatched_issuance_amounts() {
    let mut t = funding_tx(2);
    t.inputs[1].issuance = Some(3);
    spend().witness("BRANCH", &funding_w(10_000)).tx(t).rejects();
}

#[test]
fn funding_rejects_missing_issuance() {
    let mut t = funding_tx(2);
    t.inputs[0].issuance = None;
    spend().witness("BRANCH", &funding_w(10_000)).tx(t).rejects();
}

#[test]
fn funding_rejects_wrong_option_token_input() {
    let mut t = funding_tx(2);
    t.inputs[0].asset = [GR_TOKEN; 32];
    spend().witness("BRANCH", &funding_w(10_000)).tx(t).rejects();
}

#[test]
fn funding_rejects_token_amount_not_one() {
    let mut t = funding_tx(2);
    t.inputs[0].amount = 2;
    spend().witness("BRANCH", &funding_w(10_000)).tx(t).rejects();
}

#[test]
fn funding_rejects_wrong_option_token_output() {
    let mut t = funding_tx(2);
    t.outputs[0].asset = [GR_TOKEN; 32];
    spend().witness("BRANCH", &funding_w(10_000)).tx(t).rejects();
}

#[test]
fn funding_rejects_confidential_token_position() {
    spend()
        .witness("BRANCH", &funding_w(10_000))
        .tx(with_edit(funding_tx(2), confidential_input_asset))
        .rejects();
    spend()
        .witness("BRANCH", &funding_w(10_000))
        .tx(with_edit(funding_tx(2), confidential_output0_asset))
        .rejects();
}

#[test]
fn funding_rejects_index_2() {
    let mut t = funding_tx(2);
    t.inputs.push(input(2, OTHER_ASSET, 1, other()));
    t.index = 2;
    spend().witness("BRANCH", &funding_w(10_000)).tx(t).rejects();
}

#[test]
fn funding_rejects_reissuance_script_mismatch() {
    let mut t = funding_tx(2);
    t.outputs[1].script = other();
    spend().witness("BRANCH", &funding_w(10_000)).tx(t).rejects();
}

#[test]
fn funding_rejects_collateral_script_mismatch() {
    let mut t = funding_tx(2);
    t.outputs[2].script = other();
    spend().witness("BRANCH", &funding_w(10_000)).tx(t).rejects();
}

#[test]
fn funding_rejects_wrong_option_output_amount() {
    let mut t = funding_tx(2);
    t.outputs[3].amount = 3;
    spend().witness("BRANCH", &funding_w(10_000)).tx(t).rejects();
}

#[test]
fn funding_rejects_wrong_grantor_output_asset() {
    let mut t = funding_tx(2);
    t.outputs[4].asset = [OPT; 32];
    spend().witness("BRANCH", &funding_w(10_000)).tx(t).rejects();
}

// ---------------------------------------------------------------- Cancellation

#[test]
fn cancellation_change_accepts() {
    let t = tx(
        vec![input(0, COLL, 2_000, covenant())],
        vec![output(COLL, 0, covenant()), output(OPT, 2, burn()), output(GRANTOR, 2, burn())],
        0,
        0,
    );
    spend().witness("BRANCH", &cancel_w(true, 2, 2_000)).tx(t).accepts();
}

#[test]
fn cancellation_change_partial_accepts() {
    let t = tx(
        vec![input(0, COLL, 2_000, covenant())],
        vec![output(COLL, 1_000, covenant()), output(OPT, 1, burn()), output(GRANTOR, 1, burn())],
        0,
        0,
    );
    spend().witness("BRANCH", &cancel_w(true, 1, 1_000)).tx(t).accepts();
}

#[test]
fn cancellation_no_change_accepts() {
    let t = tx(
        vec![input(0, COLL, 2_000, covenant())],
        vec![output(OPT, 2, burn()), output(GRANTOR, 2, burn())],
        0,
        0,
    );
    spend().witness("BRANCH", &cancel_w(false, 2, 2_000)).tx(t).accepts();
}

#[test]
fn cancellation_accepts_unrequested_extra_output() {
    let t = tx(
        vec![input(0, COLL, 2_000, covenant())],
        vec![
            output(COLL, 0, covenant()),
            output(OPT, 2, burn()),
            output(GRANTOR, 2, burn()),
            output(OTHER_ASSET, 77, other()),
        ],
        0,
        0,
    );
    spend().witness("BRANCH", &cancel_w(true, 2, 2_000)).tx(t).accepts();
}

#[test]
fn cancellation_rejects_ratio_mismatch() {
    let t = tx(
        vec![input(0, COLL, 2_000, covenant())],
        vec![output(COLL, 500, covenant()), output(OPT, 1, burn()), output(GRANTOR, 1, burn())],
        0,
        0,
    );
    spend().witness("BRANCH", &cancel_w(true, 1, 1_500)).tx(t).rejects();
}

#[test]
fn cancellation_rejects_withdrawal_above_input() {
    // change true with withdrawn > input amount: the subtraction borrows.
    let t = tx(
        vec![input(0, COLL, 1_000, covenant())],
        vec![output(COLL, 0, covenant()), output(OPT, 2, burn()), output(GRANTOR, 2, burn())],
        0,
        0,
    );
    spend().witness("BRANCH", &cancel_w(true, 2, 2_000)).tx(t).rejects();
}

#[test]
fn cancellation_rejects_no_change_amount_mismatch() {
    let t = tx(
        vec![input(0, COLL, 2_000, covenant())],
        vec![output(OPT, 1, burn()), output(GRANTOR, 1, burn())],
        0,
        0,
    );
    spend().witness("BRANCH", &cancel_w(false, 1, 1_000)).tx(t).rejects();
}

#[test]
fn cancellation_rejects_change_script_mismatch() {
    let t = tx(
        vec![input(0, COLL, 2_000, covenant())],
        vec![output(COLL, 0, other()), output(OPT, 2, burn()), output(GRANTOR, 2, burn())],
        0,
        0,
    );
    spend().witness("BRANCH", &cancel_w(true, 2, 2_000)).tx(t).rejects();
}

#[test]
fn cancellation_rejects_change_amount_mismatch() {
    let t = tx(
        vec![input(0, COLL, 2_000, covenant())],
        vec![output(COLL, 1, covenant()), output(OPT, 2, burn()), output(GRANTOR, 2, burn())],
        0,
        0,
    );
    spend().witness("BRANCH", &cancel_w(true, 2, 2_000)).tx(t).rejects();
}

#[test]
fn cancellation_rejects_option_burn_amount() {
    let t = tx(
        vec![input(0, COLL, 2_000, covenant())],
        vec![output(COLL, 0, covenant()), output(OPT, 1, burn()), output(GRANTOR, 2, burn())],
        0,
        0,
    );
    spend().witness("BRANCH", &cancel_w(true, 2, 2_000)).tx(t).rejects();
}

#[test]
fn cancellation_rejects_non_burn_grantor_output() {
    let t = tx(
        vec![input(0, COLL, 2_000, covenant())],
        vec![output(COLL, 0, covenant()), output(OPT, 2, burn()), output(GRANTOR, 2, covenant())],
        0,
        0,
    );
    spend().witness("BRANCH", &cancel_w(true, 2, 2_000)).tx(t).rejects();
}

#[test]
fn cancellation_rejects_wrong_grantor_asset_burn() {
    let t = tx(
        vec![input(0, COLL, 2_000, covenant())],
        vec![output(COLL, 0, covenant()), output(OPT, 2, burn()), output(OPT, 2, burn())],
        0,
        0,
    );
    spend().witness("BRANCH", &cancel_w(true, 2, 2_000)).tx(t).rejects();
}

#[test]
fn cancellation_rejects_when_not_at_input_0() {
    let t = tx(
        vec![input(0, OTHER_ASSET, 1, other()), input(1, COLL, 2_000, covenant())],
        vec![output(COLL, 0, covenant()), output(OPT, 2, burn()), output(GRANTOR, 2, burn())],
        1,
        0,
    );
    spend().witness("BRANCH", &cancel_w(true, 2, 2_000)).tx(t).rejects();
}

#[test]
fn cancellation_rejects_confidential_input_value() {
    let t = with_edit(
        tx(
            vec![input(0, COLL, 2_000, covenant())],
            vec![output(COLL, 0, covenant()), output(OPT, 2, burn()), output(GRANTOR, 2, burn())],
            0,
            0,
        ),
        confidential_input_value,
    );
    spend().witness("BRANCH", &cancel_w(true, 2, 2_000)).tx(t).rejects();
}

// ---------------------------------------------------------------- Exercise

fn exercise_change_tx(locktime: u32) -> Tx {
    tx(
        vec![input(0, COLL, 2_000, covenant())],
        vec![output(COLL, 0, covenant()), output(OPT, 2, burn()), output(SETTLE, 10_000, covenant())],
        0,
        locktime,
    )
}

fn exercise_no_change_tx(locktime: u32) -> Tx {
    tx(
        vec![input(0, COLL, 2_000, covenant())],
        vec![output(OPT, 2, burn()), output(SETTLE, 10_000, covenant())],
        0,
        locktime,
    )
}

#[test]
fn exercise_change_accepts_at_start_time() {
    spend().witness("BRANCH", &exercise_w(true, 2, 2_000, 10_000)).tx(exercise_change_tx(START)).accepts();
}

#[test]
fn exercise_no_change_accepts_at_start_time() {
    spend().witness("BRANCH", &exercise_w(false, 2, 2_000, 10_000)).tx(exercise_no_change_tx(START)).accepts();
}

#[test]
fn exercise_accepts_after_expiry_no_upper_bound() {
    spend().witness("BRANCH", &exercise_w(true, 2, 2_000, 10_000)).tx(exercise_change_tx(EXPIRY + 10_000)).accepts();
}

#[test]
fn exercise_rejects_before_start_time() {
    spend().witness("BRANCH", &exercise_w(true, 2, 2_000, 10_000)).tx(exercise_change_tx(START - 1)).rejects();
}

#[test]
fn exercise_rejects_final_sequence() {
    let mut t = exercise_change_tx(START);
    t.inputs[0].sequence = 0xffff_ffff;
    spend().witness("BRANCH", &exercise_w(true, 2, 2_000, 10_000)).tx(t).rejects();
}

#[test]
fn exercise_rejects_settlement_ratio() {
    let mut t = exercise_change_tx(START);
    t.outputs[2].amount = 9_999;
    spend().witness("BRANCH", &exercise_w(true, 2, 2_000, 9_999)).tx(t).rejects();
}

#[test]
fn exercise_rejects_settlement_output_amount_mismatch() {
    let mut t = exercise_change_tx(START);
    t.outputs[2].amount = 9_999;
    spend().witness("BRANCH", &exercise_w(true, 2, 2_000, 10_000)).tx(t).rejects();
}

#[test]
fn exercise_rejects_settlement_script_mismatch() {
    let mut t = exercise_change_tx(START);
    t.outputs[2].script = other();
    spend().witness("BRANCH", &exercise_w(true, 2, 2_000, 10_000)).tx(t).rejects();
}

#[test]
fn exercise_rejects_option_burn_amount() {
    let mut t = exercise_change_tx(START);
    t.outputs[1].amount = 1;
    spend().witness("BRANCH", &exercise_w(true, 2, 2_000, 10_000)).tx(t).rejects();
}

#[test]
fn exercise_rejects_collateral_ratio() {
    spend().witness("BRANCH", &exercise_w(true, 2, 1_999, 10_000)).tx(exercise_change_tx(START)).rejects();
}

#[test]
fn exercise_rejects_no_change_wrong_output_order() {
    // With change false the burn is output 0; a settlement output in that position is rejected.
    let t = tx(
        vec![input(0, COLL, 2_000, covenant())],
        vec![output(SETTLE, 10_000, covenant()), output(OPT, 2, burn())],
        0,
        START,
    );
    spend().witness("BRANCH", &exercise_w(false, 2, 2_000, 10_000)).tx(t).rejects();
}

// ---------------------------------------------------------------- Settlement claim

fn settlement_change_tx(locktime: u32) -> Tx {
    tx(
        vec![input(0, SETTLE, 10_000, covenant())],
        vec![output(SETTLE, 0, covenant()), output(GRANTOR, 2, burn())],
        0,
        locktime,
    )
}

#[test]
fn settlement_change_accepts_at_start_time() {
    spend().witness("BRANCH", &settlement_w(true, 2, 10_000)).tx(settlement_change_tx(START)).accepts();
}

#[test]
fn settlement_no_change_accepts() {
    let t = tx(vec![input(0, SETTLE, 10_000, covenant())], vec![output(GRANTOR, 2, burn())], 0, START);
    spend().witness("BRANCH", &settlement_w(false, 2, 10_000)).tx(t).accepts();
}

#[test]
fn settlement_rejects_before_start_time() {
    spend().witness("BRANCH", &settlement_w(true, 2, 10_000)).tx(settlement_change_tx(START - 1)).rejects();
}

#[test]
fn settlement_rejects_ratio() {
    spend().witness("BRANCH", &settlement_w(true, 2, 9_999)).tx(settlement_change_tx(START)).rejects();
}

#[test]
fn settlement_rejects_wrong_burn_asset() {
    let mut t = settlement_change_tx(START);
    t.outputs[1].asset = [OPT; 32];
    spend().witness("BRANCH", &settlement_w(true, 2, 10_000)).tx(t).rejects();
}

#[test]
fn settlement_rejects_non_burn_grantor_output() {
    let mut t = settlement_change_tx(START);
    t.outputs[1].script = covenant();
    spend().witness("BRANCH", &settlement_w(true, 2, 10_000)).tx(t).rejects();
}

#[test]
fn settlement_rejects_change_script_mismatch() {
    let mut t = settlement_change_tx(START);
    t.outputs[0].script = other();
    spend().witness("BRANCH", &settlement_w(true, 2, 10_000)).tx(t).rejects();
}

#[test]
fn settlement_rejects_when_not_at_input_0() {
    let t = tx(
        vec![input(0, OTHER_ASSET, 1, other()), input(1, SETTLE, 10_000, covenant())],
        vec![output(SETTLE, 0, covenant()), output(GRANTOR, 2, burn())],
        1,
        START,
    );
    spend().witness("BRANCH", &settlement_w(true, 2, 10_000)).tx(t).rejects();
}

// ---------------------------------------------------------------- Expiry reclaim

fn expiry_change_tx(locktime: u32) -> Tx {
    tx(
        vec![input(0, COLL, 2_000, covenant())],
        vec![output(COLL, 0, covenant()), output(GRANTOR, 2, burn())],
        0,
        locktime,
    )
}

#[test]
fn expiry_change_accepts_at_expiry_time() {
    spend().witness("BRANCH", &expiry_w(true, 2, 2_000)).tx(expiry_change_tx(EXPIRY)).accepts();
}

#[test]
fn expiry_no_change_accepts() {
    let t = tx(vec![input(0, COLL, 2_000, covenant())], vec![output(GRANTOR, 2, burn())], 0, EXPIRY);
    spend().witness("BRANCH", &expiry_w(false, 2, 2_000)).tx(t).accepts();
}

#[test]
fn expiry_accepts_long_after_expiry_no_upper_bound() {
    spend().witness("BRANCH", &expiry_w(true, 2, 2_000)).tx(expiry_change_tx(EXPIRY + 100_000)).accepts();
}

#[test]
fn expiry_rejects_before_expiry_time() {
    spend().witness("BRANCH", &expiry_w(true, 2, 2_000)).tx(expiry_change_tx(EXPIRY - 1)).rejects();
    // START_TIME < EXPIRY_TIME: START alone does not satisfy the expiry lower bound.
    spend().witness("BRANCH", &expiry_w(true, 2, 2_000)).tx(expiry_change_tx(START)).rejects();
}

#[test]
fn expiry_rejects_ratio() {
    spend().witness("BRANCH", &expiry_w(true, 2, 1_500)).tx(expiry_change_tx(EXPIRY)).rejects();
}

#[test]
fn expiry_rejects_wrong_burn_asset() {
    let mut t = expiry_change_tx(EXPIRY);
    t.outputs[1].asset = [OPT; 32];
    spend().witness("BRANCH", &expiry_w(true, 2, 2_000)).tx(t).rejects();
}

#[test]
fn expiry_rejects_no_change_amount_mismatch() {
    let t = tx(vec![input(0, COLL, 2_000, covenant())], vec![output(GRANTOR, 2, burn())], 0, EXPIRY);
    spend().witness("BRANCH", &expiry_w(false, 2, 1_000)).tx(t).rejects();
}
