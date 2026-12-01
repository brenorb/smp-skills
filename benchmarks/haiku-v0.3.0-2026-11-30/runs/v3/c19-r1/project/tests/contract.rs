mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Asset id bytes (each asset id is 32 copies of the byte).
const COLL: u8 = 0x11; // collateral asset
const SETTL: u8 = 0x22; // settlement asset
const OPT: u8 = 0x33; // option asset
const GRT: u8 = 0x44; // grantor asset
const OPT_TOK: u8 = 0x55; // option reissuance token
const GRT_TOK: u8 = 0x66; // grantor reissuance token
const OTHER: u8 = 0x99; // unrelated asset

const COV: u8 = 0x51; // covenant script (input scripts and change outputs)
const OTHER_SCRIPT: u8 = 0x52; // unrelated script
const BURN: u8 = 0x6a; // OP_RETURN: a null-datum burn output

const START: u32 = 1_700_000_000;
const EXPIRY: u32 = 1_800_000_000;

fn id(b: u8) -> String {
    format!("0x{}", hex::encode([b; 32]))
}

fn zero() -> String {
    id(0)
}

fn spend() -> Spend<'static> {
    Spend::new(SOURCE)
        .param("START_TIME", &START.to_string())
        .param("EXPIRY_TIME", &EXPIRY.to_string())
        .param("COLLATERAL_ASSET_ID", &id(COLL))
        .param("SETTLEMENT_ASSET_ID", &id(SETTL))
        .param("OPTION_ASSET_ID", &id(OPT))
        .param("GRANTOR_ASSET_ID", &id(GRT))
        .param("OPTION_REISSUANCE_TOKEN_ID", &id(OPT_TOK))
        .param("GRANTOR_REISSUANCE_TOKEN_ID", &id(GRT_TOK))
        .param("COLLATERAL_PER_CONTRACT", "10")
        .param("SETTLEMENT_PER_CONTRACT", "20")
}

fn accepts(witness: &str, tx: Tx) {
    spend().witness("BRANCH", witness).tx(tx).accepts();
}

fn rejects(witness: &str, tx: Tx) {
    spend().witness("BRANCH", witness).tx(tx).rejects();
}

fn inp(asset: u8, amount: u64) -> Input {
    Input { asset: [asset; 32], amount, ..Default::default() }
}

fn inp_iss(asset: u8, amount: u64, issuance: Option<u64>) -> Input {
    Input { issuance, ..inp(asset, amount) }
}

fn out(asset: u8, amount: u64, script: u8) -> Output {
    Output { asset: [asset; 32], amount, script: vec![script] }
}

fn cov(asset: u8, amount: u64) -> Output {
    out(asset, amount, COV)
}

fn burn(asset: u8, amount: u64) -> Output {
    out(asset, amount, BURN)
}

fn tx(inputs: Vec<Input>, outputs: Vec<Output>, locktime: u32) -> Tx {
    Tx { inputs, outputs, locktime, ..Default::default() }
}

// Branch witness literals (selector nesting as in the request).
fn funding(expected_settlement: u64) -> String {
    let z = zero();
    format!("Left(Left(({expected_settlement}, {z}, {z}, {z}, {z}, {z}, {z}, {z}, {z})))")
}

fn exercise(change: bool, n: u64, collateral: u64, settlement: u64) -> String {
    format!("Left(Right(Left(({change}, {n}, {collateral}, {settlement}))))")
}

fn settlement(change: bool, n: u64, s: u64) -> String {
    format!("Left(Right(Right(({change}, {n}, {s}))))")
}

fn expiry(change: bool, n: u64, c: u64) -> String {
    format!("Right(Left(({change}, {n}, {c})))")
}

fn cancellation(change: bool, n: u64, c: u64) -> String {
    format!("Right(Right(({change}, {n}, {c})))")
}

// ---------- Funding ----------

// Funding transaction: option token at input 0, grantor token at input 1, both carrying
// explicit issuance amount `n`; collateral `c` at output 2; option/grantor assets at 3/4.
fn funding_tx(n: u64, c: u64) -> Tx {
    tx(
        vec![inp_iss(OPT_TOK, 1, Some(n)), inp_iss(GRT_TOK, 1, Some(n))],
        vec![
            cov(OPT_TOK, 1),
            cov(GRT_TOK, 1),
            cov(COLL, c),
            out(OPT, n, OTHER_SCRIPT),
            out(GRT, n, OTHER_SCRIPT),
        ],
        0,
    )
}

#[test]
fn funding_accepts_at_index0() {
    accepts(&funding(100), funding_tx(5, 50));
}

#[test]
fn funding_accepts_at_index1() {
    accepts(&funding(100), Tx { index: 1, ..funding_tx(5, 50) });
}

#[test]
fn funding_accepts_zero_contracts() {
    accepts(&funding(0), funding_tx(0, 0));
}

#[test]
fn funding_rejects_index2() {
    let mut t = funding_tx(5, 50);
    t.inputs.push(inp(OTHER, 1));
    t.index = 2;
    rejects(&funding(100), t);
}

#[test]
fn funding_rejects_wrong_expected_settlement() {
    rejects(&funding(101), funding_tx(5, 50));
}

#[test]
fn funding_rejects_collateral_ratio() {
    rejects(&funding(100), funding_tx(5, 51));
}

#[test]
fn funding_rejects_option_token_wrong_asset() {
    let mut t = funding_tx(5, 50);
    t.inputs[0].asset = [OTHER; 32];
    rejects(&funding(100), t);
}

#[test]
fn funding_rejects_grantor_token_amount_not_one() {
    let mut t = funding_tx(5, 50);
    t.inputs[1].amount = 2;
    rejects(&funding(100), t);
}

#[test]
fn funding_rejects_missing_issuance() {
    let mut t = funding_tx(5, 50);
    t.inputs[1].issuance = None;
    rejects(&funding(100), t);
}

#[test]
fn funding_rejects_issuance_mismatch() {
    let mut t = funding_tx(5, 50);
    t.inputs[1].issuance = Some(4);
    rejects(&funding(100), t);
}

#[test]
fn funding_rejects_script_mismatch() {
    let mut t = funding_tx(5, 50);
    t.outputs[2].script = vec![OTHER_SCRIPT];
    rejects(&funding(100), t);
}

#[test]
fn funding_rejects_grantor_token_output_script() {
    let mut t = funding_tx(5, 50);
    t.outputs[1].script = vec![OTHER_SCRIPT];
    rejects(&funding(100), t);
}

#[test]
fn funding_rejects_option_amount() {
    let mut t = funding_tx(5, 50);
    t.outputs[3].amount = 4;
    rejects(&funding(100), t);
}

#[test]
fn funding_rejects_grantor_output_asset() {
    let mut t = funding_tx(5, 50);
    t.outputs[4].asset = [OPT; 32];
    rejects(&funding(100), t);
}

#[test]
fn funding_zero_settlement_per_contract_requires_zero() {
    // n = 0 with expected settlement 0 passes exact_ratio(0, 0, 0).
    spend()
        .param("SETTLEMENT_PER_CONTRACT", "0")
        .witness("BRANCH", &funding(0))
        .tx(funding_tx(0, 0))
        .accepts();
    // n = 5 with expected settlement 0 fails exact_ratio(0, 0, 5).
    spend()
        .param("SETTLEMENT_PER_CONTRACT", "0")
        .witness("BRANCH", &funding(0))
        .tx(funding_tx(5, 50))
        .rejects();
}

// Confidential reissuance positions (negative cases only: independent hash_to_curve values are not
// computable from the test side, so no positive confidential case is claimed).
use simplex::simplicityhl::elements::{Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const GEN_X: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";

fn gen_point(prefix: &str) -> Vec<u8> {
    hex::decode(format!("{prefix}{GEN_X}")).unwrap()
}

// Input 0 with confidential asset and value; the commitments are the secp256k1 generator G,
// which does not equal hash_to_curve(OPT_TOK) + generate(0).
fn confidential_token_input0(_tx: &mut Transaction, utxos: &mut Vec<ElementsUtxo>) {
    utxos[0].asset = confidential::Asset::from_commitment(&gen_point("0a")).unwrap();
    utxos[0].value = confidential::Value::from_commitment(&gen_point("08")).unwrap();
}

// Input 0 with explicit asset but confidential value: a mixed position is not a valid reissuance.
fn mixed_token_input0(_tx: &mut Transaction, utxos: &mut Vec<ElementsUtxo>) {
    utxos[0].value = confidential::Value::from_commitment(&gen_point("08")).unwrap();
}

#[test]
fn funding_rejects_confidential_token_with_unmatched_commitment() {
    let t = Tx { edit: Some(confidential_token_input0), ..funding_tx(5, 50) };
    rejects(&funding(100), t);
}

#[test]
fn funding_rejects_mixed_explicit_asset_confidential_value() {
    let t = Tx { edit: Some(mixed_token_input0), ..funding_tx(5, 50) };
    rejects(&funding(100), t);
}

// ---------- Cancellation (no time lock) ----------

#[test]
fn cancel_with_change_accepts() {
    accepts(&cancellation(true, 5, 50), tx(vec![inp(COLL, 100)], vec![cov(COLL, 50), burn(OPT, 5), burn(GRT, 5)], 0));
}

#[test]
fn cancel_without_change_accepts() {
    accepts(&cancellation(false, 5, 50), tx(vec![inp(COLL, 50)], vec![burn(OPT, 5), burn(GRT, 5)], 0));
}

#[test]
fn cancel_zero_change_accepts() {
    accepts(&cancellation(true, 5, 50), tx(vec![inp(COLL, 50)], vec![cov(COLL, 0), burn(OPT, 5), burn(GRT, 5)], 0));
}

#[test]
fn cancel_ignores_input_asset_identity() {
    accepts(&cancellation(true, 5, 50), tx(vec![inp(OTHER, 100)], vec![cov(COLL, 50), burn(OPT, 5), burn(GRT, 5)], 0));
}

#[test]
fn cancel_rejects_change_amount() {
    rejects(&cancellation(true, 5, 50), tx(vec![inp(COLL, 100)], vec![cov(COLL, 49), burn(OPT, 5), burn(GRT, 5)], 0));
}

#[test]
fn cancel_rejects_change_asset() {
    rejects(&cancellation(true, 5, 50), tx(vec![inp(COLL, 100)], vec![cov(OPT, 50), burn(OPT, 5), burn(GRT, 5)], 0));
}

#[test]
fn cancel_rejects_change_script() {
    rejects(
        &cancellation(true, 5, 50),
        tx(vec![inp(COLL, 100)], vec![out(COLL, 50, OTHER_SCRIPT), burn(OPT, 5), burn(GRT, 5)], 0),
    );
}

#[test]
fn cancel_rejects_borrow() {
    rejects(&cancellation(true, 5, 50), tx(vec![inp(COLL, 40)], vec![cov(COLL, 0), burn(OPT, 5), burn(GRT, 5)], 0));
}

#[test]
fn cancel_without_change_rejects_partial_withdrawal() {
    rejects(&cancellation(false, 5, 50), tx(vec![inp(COLL, 100)], vec![burn(OPT, 5), burn(GRT, 5)], 0));
}

#[test]
fn cancel_rejects_non_exact_ratio() {
    rejects(&cancellation(false, 5, 55), tx(vec![inp(COLL, 55)], vec![burn(OPT, 5), burn(GRT, 5)], 0));
}

#[test]
fn cancel_rejects_wrong_contract_count() {
    rejects(&cancellation(false, 4, 50), tx(vec![inp(COLL, 50)], vec![burn(OPT, 4), burn(GRT, 4)], 0));
}

#[test]
fn cancel_rejects_missing_option_burn() {
    rejects(&cancellation(false, 5, 50), tx(vec![inp(COLL, 50)], vec![out(OPT, 5, COV), burn(GRT, 5)], 0));
}

#[test]
fn cancel_rejects_grantor_burn_amount() {
    rejects(&cancellation(false, 5, 50), tx(vec![inp(COLL, 50)], vec![burn(OPT, 5), burn(GRT, 4)], 0));
}

#[test]
fn cancel_rejects_option_burn_wrong_asset() {
    rejects(&cancellation(false, 5, 50), tx(vec![inp(COLL, 50)], vec![burn(COLL, 5), burn(GRT, 5)], 0));
}

#[test]
fn cancel_rejects_execution_not_at_index0() {
    let t = Tx { index: 1, ..tx(vec![inp(OTHER, 1), inp(COLL, 50)], vec![burn(OPT, 5), burn(GRT, 5)], 0) };
    rejects(&cancellation(false, 5, 50), t);
}

// ---------- Exercise (time lock START_TIME, no upper bound) ----------

#[test]
fn exercise_with_change_accepts() {
    accepts(
        &exercise(true, 5, 50, 100),
        tx(vec![inp(COLL, 100)], vec![cov(COLL, 50), burn(OPT, 5), cov(SETTL, 100)], START),
    );
}

#[test]
fn exercise_without_change_accepts() {
    accepts(&exercise(false, 5, 50, 100), tx(vec![inp(COLL, 50)], vec![burn(OPT, 5), cov(SETTL, 100)], START));
}

#[test]
fn exercise_accepts_after_expiry_time() {
    accepts(&exercise(false, 5, 50, 100), tx(vec![inp(COLL, 50)], vec![burn(OPT, 5), cov(SETTL, 100)], 1_900_000_000));
}

#[test]
fn exercise_rejects_before_start() {
    rejects(&exercise(false, 5, 50, 100), tx(vec![inp(COLL, 50)], vec![burn(OPT, 5), cov(SETTL, 100)], START - 1));
}

#[test]
fn exercise_rejects_zero_locktime() {
    rejects(&exercise(false, 5, 50, 100), tx(vec![inp(COLL, 50)], vec![burn(OPT, 5), cov(SETTL, 100)], 0));
}

#[test]
fn exercise_rejects_final_sequence() {
    let t = Tx { inputs: vec![Input { sequence: 0xffff_ffff, ..inp(COLL, 50) }], ..tx(vec![], vec![burn(OPT, 5), cov(SETTL, 100)], START) };
    rejects(&exercise(false, 5, 50, 100), t);
}

#[test]
fn exercise_rejects_settlement_ratio() {
    rejects(&exercise(false, 5, 50, 99), tx(vec![inp(COLL, 50)], vec![burn(OPT, 5), cov(SETTL, 99)], START));
}

#[test]
fn exercise_rejects_settlement_output_amount() {
    rejects(&exercise(false, 5, 50, 100), tx(vec![inp(COLL, 50)], vec![burn(OPT, 5), cov(SETTL, 99)], START));
}

#[test]
fn exercise_rejects_settlement_output_script() {
    rejects(
        &exercise(false, 5, 50, 100),
        tx(vec![inp(COLL, 50)], vec![burn(OPT, 5), out(SETTL, 100, OTHER_SCRIPT)], START),
    );
}

#[test]
fn exercise_rejects_option_burn_missing() {
    rejects(&exercise(false, 5, 50, 100), tx(vec![inp(COLL, 50)], vec![cov(OPT, 5), cov(SETTL, 100)], START));
}

#[test]
fn exercise_rejects_collateral_ratio() {
    rejects(&exercise(false, 5, 55, 100), tx(vec![inp(COLL, 55)], vec![burn(OPT, 5), cov(SETTL, 100)], START));
}

// ---------- Settlement claim (time lock START_TIME) ----------

#[test]
fn settle_with_change_accepts() {
    accepts(&settlement(true, 5, 100), tx(vec![inp(SETTL, 150)], vec![cov(SETTL, 50), burn(GRT, 5)], START));
}

#[test]
fn settle_without_change_accepts() {
    accepts(&settlement(false, 5, 100), tx(vec![inp(SETTL, 100)], vec![burn(GRT, 5)], START));
}

#[test]
fn settle_rejects_before_start() {
    rejects(&settlement(false, 5, 100), tx(vec![inp(SETTL, 100)], vec![burn(GRT, 5)], START - 1));
}

#[test]
fn settle_rejects_settlement_ratio() {
    rejects(&settlement(false, 5, 95), tx(vec![inp(SETTL, 95)], vec![burn(GRT, 5)], START));
}

#[test]
fn settle_rejects_contract_count() {
    rejects(&settlement(false, 4, 100), tx(vec![inp(SETTL, 100)], vec![burn(GRT, 4)], START));
}

#[test]
fn settle_rejects_missing_grantor_burn() {
    rejects(&settlement(false, 5, 100), tx(vec![inp(SETTL, 100)], vec![cov(GRT, 5)], START));
}

#[test]
fn settle_rejects_change_script() {
    rejects(
        &settlement(true, 5, 100),
        tx(vec![inp(SETTL, 150)], vec![out(SETTL, 50, OTHER_SCRIPT), burn(GRT, 5)], START),
    );
}

#[test]
fn settle_rejects_change_mismatch() {
    rejects(&settlement(true, 5, 100), tx(vec![inp(SETTL, 150)], vec![cov(SETTL, 49), burn(GRT, 5)], START));
}

// ---------- Expiry reclaim (time lock EXPIRY_TIME) ----------

#[test]
fn expiry_with_change_accepts() {
    accepts(&expiry(true, 5, 50), tx(vec![inp(COLL, 100)], vec![cov(COLL, 50), burn(GRT, 5)], EXPIRY));
}

#[test]
fn expiry_without_change_accepts() {
    accepts(&expiry(false, 5, 50), tx(vec![inp(COLL, 50)], vec![burn(GRT, 5)], EXPIRY));
}

#[test]
fn expiry_accepts_after_expiry_time() {
    accepts(&expiry(false, 5, 50), tx(vec![inp(COLL, 50)], vec![burn(GRT, 5)], 2_000_000_000));
}

#[test]
fn expiry_rejects_before_expiry_time() {
    rejects(&expiry(false, 5, 50), tx(vec![inp(COLL, 50)], vec![burn(GRT, 5)], EXPIRY - 1));
}

#[test]
fn expiry_rejects_start_time_only() {
    rejects(&expiry(false, 5, 50), tx(vec![inp(COLL, 50)], vec![burn(GRT, 5)], START));
}

#[test]
fn expiry_rejects_collateral_ratio() {
    rejects(&expiry(false, 5, 55), tx(vec![inp(COLL, 55)], vec![burn(GRT, 5)], EXPIRY));
}

#[test]
fn expiry_rejects_option_burn_instead_of_grantor() {
    rejects(&expiry(false, 5, 50), tx(vec![inp(COLL, 50)], vec![burn(OPT, 5)], EXPIRY));
}
