//! Offline execution tests for the five-branch option covenant.
//! Each case builds a real Elements transaction environment (inputs, outputs,
//! explicit assets/amounts, issuances, OP_RETURN burns, lock time) and executes
//! the instantiated program with the spender witness.
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential, AssetId, Script};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::BitMachine;
use simplex::simplicityhl::{
    Arguments, TemplateAst, UnstableFeatures, Value, WitnessNameToValueMap, WitnessValues,
};
use std::{collections::HashMap, sync::Arc};

const SRC: &str = include_str!("../simf/contract.simf");

// Deterministic asset identifiers (explicit 32-byte IDs).
const CA: u8 = 0x11; // collateral
const SA: u8 = 0x22; // settlement
const OA: u8 = 0x33; // option
const GA: u8 = 0x44; // grantor
const OT: u8 = 0x55; // option reissuance token
const GT: u8 = 0x66; // grantor reissuance token

// Lock times: START/EXPIRY are time-based (>= 500000000) so the time lock applies.
const START: u32 = 500_000_100;
const EXPIRY: u32 = 500_000_900;

fn h(b: u8) -> String {
    format!("0x{}", format!("{b:02x}").repeat(32))
}

fn zero() -> String {
    h(0)
}

fn param(name: &str, overrides: &[(&str, String)]) -> String {
    if let Some((_, v)) = overrides.iter().find(|(k, _)| *k == name) {
        return v.clone();
    }
    match name {
        "START_TIME" => START.to_string(),
        "EXPIRY_TIME" => EXPIRY.to_string(),
        "COLLATERAL_ASSET_ID" => h(CA),
        "SETTLEMENT_ASSET_ID" => h(SA),
        "OPTION_ASSET_ID" => h(OA),
        "GRANTOR_ASSET_ID" => h(GA),
        "OPTION_REISSUANCE_TOKEN_ID" => h(OT),
        "GRANTOR_REISSUANCE_TOKEN_ID" => h(GT),
        "COLLATERAL_PER_CONTRACT" => "100".to_string(),
        "SETTLEMENT_PER_CONTRACT" => "50".to_string(),
        other => panic!("unknown parameter {other}"),
    }
}

#[derive(Clone)]
struct Inp {
    asset: u8,
    amount: u64,
    script: Script,
    sequence: u32,
    issuance: Option<u64>,
}

#[derive(Clone)]
struct Out {
    asset: u8,
    amount: u64,
    script: Script,
}

#[derive(Clone)]
struct Tx {
    inputs: Vec<Inp>,
    outputs: Vec<Out>,
    index: u32,
    locktime: u32,
}

fn script_s() -> Script {
    Script::from(vec![0x51, 0x52])
}

fn script_other() -> Script {
    Script::from(vec![0x53])
}

fn burn_script() -> Script {
    Script::from(vec![0x6a, 0x01, 0x42])
}

fn inp(asset: u8, amount: u64) -> Inp {
    Inp { asset, amount, script: script_s(), sequence: 0xffff_fffe, issuance: None }
}

fn inp_iss(asset: u8, amount: u64, issuance: u64) -> Inp {
    Inp { issuance: Some(issuance), ..inp(asset, amount) }
}

fn out(asset: u8, amount: u64) -> Out {
    Out { asset, amount, script: script_s() }
}

fn out_script(asset: u8, amount: u64, script: Script) -> Out {
    Out { asset, amount, script }
}

fn burn(asset: u8, amount: u64) -> Out {
    Out { asset, amount, script: burn_script() }
}

fn tx(inputs: Vec<Inp>, outputs: Vec<Out>) -> Tx {
    Tx { inputs, outputs, index: 0, locktime: START + 400 }
}

fn environment(cmr: simplex::simplicityhl::simplicity::Cmr, spec: &Tx) -> ElementsEnv<Arc<elements::Transaction>> {
    let inputs = spec
        .inputs
        .iter()
        .map(|i| {
            let mut ti = elements::TxIn {
                sequence: elements::Sequence(i.sequence),
                ..Default::default()
            };
            if let Some(n) = i.issuance {
                ti.asset_issuance.amount = confidential::Value::Explicit(n);
            }
            ti
        })
        .collect();
    let utxos = spec
        .inputs
        .iter()
        .map(|i| ElementsUtxo {
            script_pubkey: i.script.clone(),
            asset: confidential::Asset::Explicit(AssetId::from_byte_array([i.asset; 32])),
            value: confidential::Value::Explicit(i.amount),
        })
        .collect();
    let outputs = spec
        .outputs
        .iter()
        .map(|o| elements::TxOut {
            asset: confidential::Asset::Explicit(AssetId::from_byte_array([o.asset; 32])),
            value: confidential::Value::Explicit(o.amount),
            script_pubkey: o.script.clone(),
            ..Default::default()
        })
        .collect();
    let tx = elements::Transaction {
        version: 2,
        lock_time: elements::LockTime::from_consensus(spec.locktime),
        input: inputs,
        output: outputs,
    };
    let key: [u8; 32] = [
        0x50, 0x92, 0x9b, 0x74, 0xc1, 0xa0, 0x49, 0x54, 0xb7, 0x8b, 0x4b, 0x60, 0x35, 0xe9, 0x7a, 0x5e,
        0x07, 0x8a, 0x5a, 0x0f, 0x28, 0xec, 0x96, 0xd5, 0x47, 0xbf, 0xee, 0x9a, 0xce, 0x80, 0x3a, 0xc0,
    ];
    let mut ctrl = vec![0xbe];
    ctrl.extend_from_slice(&key);
    ElementsEnv::new(
        Arc::new(tx),
        utxos,
        spec.index,
        cmr,
        elements::taproot::ControlBlock::from_slice(&ctrl).unwrap(),
        None,
        elements::BlockHash::from_byte_array([0; 32]),
    )
}

/// Evaluates the covenant. Err(stage: message) on any compile/parse/execution failure.
fn evaluate(spec: &Tx, witness: &str, overrides: &[(&str, String)]) -> Result<(), String> {
    let template = TemplateAst::new_with_unstable(SRC, &UnstableFeatures::all(), Box::new(ElementsJetHinter))
        .map_err(|e| format!("compilation: {e}"))?;
    let mut arguments = HashMap::new();
    for (name, ty) in template.parameters().iter() {
        let text = param(name.as_str(), overrides);
        let value = Value::parse_from_str(&text, ty).map_err(|e| format!("arguments: {e}"))?;
        arguments.insert(name.clone(), value);
    }
    let program = template
        .instantiate(Arguments::from_map(arguments), false)
        .map_err(|e| format!("arguments: {e}"))?;
    let env = environment(program.commit().cmr(), spec);
    let mut witnesses = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        if name.as_str() == "BRANCH" {
            let value = Value::parse_from_str(witness, ty).map_err(|e| format!("witness-parsing: {e}"))?;
            witnesses.insert(name.clone(), value);
        }
    }
    let satisfied = program
        .satisfy(WitnessValues::from_map(witnesses))
        .map_err(|e| format!("satisfaction: {e}"))?;
    let redeem = satisfied.redeem().prune(&env).map_err(|e| format!("execution: {e}"))?;
    let mut machine = BitMachine::for_program(&redeem).map_err(|e| format!("execution: {e}"))?;
    machine.exec(&redeem, &env).map_err(|e| format!("execution: {e}"))?;
    Ok(())
}

fn accept(spec: &Tx, witness: &str) {
    if let Err(e) = evaluate(spec, witness, &[]) {
        panic!("expected acceptance, got {e}");
    }
}

fn reject(spec: &Tx, witness: &str) {
    match evaluate(spec, witness, &[]) {
        Ok(()) => panic!("expected rejection, program accepted"),
        Err(e) => assert!(e.starts_with("execution:"), "expected execution failure, got {e}"),
    }
}

// ---------- witness encodings (BRANCH) ----------

// Funding: (expected_settlement, 8 blinding placeholders); explicit path ignores blinders.
fn w_fund(settle: u64) -> String {
    let z = zero();
    format!("Left(Left(({settle}, {z}, {z}, {z}, {z}, {z}, {z}, {z}, {z})))")
}

fn w_exercise(change: bool, n: u64, c: u64, s: u64) -> String {
    format!("Left(Right(Left(({change}, {n}, {c}, {s}))))")
}

fn w_settle(change: bool, n: u64, s: u64) -> String {
    format!("Left(Right(Right(({change}, {n}, {s}))))")
}

fn w_expiry(change: bool, n: u64, c: u64) -> String {
    format!("Right(Left(({change}, {n}, {c})))")
}

fn w_cancel(change: bool, n: u64, c: u64) -> String {
    format!("Right(Right(({change}, {n}, {c})))")
}

// Standard funding transaction: option/grantor tokens at inputs 0/1 with issuance n,
// collateral c at output 2, option/grantor outputs at 3/4.
fn funding_tx(n: u64, c: u64) -> Tx {
    tx(
        vec![inp_iss(OT, 1, n), inp_iss(GT, 1, n)],
        vec![
            out(OT, 1),
            out(GT, 1),
            out(CA, c),
            out(OA, n),
            out(GA, n),
        ],
    )
}

// ---------- funding ----------

#[test]
fn funding_accepts_valid_issuance_at_index_0_and_1() {
    accept(&funding_tx(2, 200), &w_fund(100));
    let mut at1 = funding_tx(2, 200);
    at1.index = 1;
    accept(&at1, &w_fund(100));
}

#[test]
fn funding_rejects_issuance_amount_mismatch() {
    let mut t = funding_tx(2, 200);
    t.inputs[1].issuance = Some(3);
    reject(&t, &w_fund(100));
}

#[test]
fn funding_rejects_collateral_ratio_mismatch() {
    reject(&funding_tx(2, 150), &w_fund(100));
}

#[test]
fn funding_rejects_settlement_ratio_mismatch() {
    reject(&funding_tx(2, 200), &w_fund(90));
}

#[test]
fn funding_rejects_index_two() {
    let mut t = funding_tx(2, 200);
    t.inputs.push(inp(CA, 1));
    t.index = 2;
    reject(&t, &w_fund(100));
}

#[test]
fn funding_rejects_script_mismatch_on_grantor_token_output() {
    let mut t = funding_tx(2, 200);
    t.outputs[1].script = script_other();
    reject(&t, &w_fund(100));
}

#[test]
fn funding_rejects_token_amount_not_one() {
    let mut t = funding_tx(2, 200);
    t.outputs[0].amount = 2;
    reject(&t, &w_fund(100));
}

#[test]
fn funding_rejects_option_output_amount_mismatch() {
    let mut t = funding_tx(2, 200);
    t.outputs[3].amount = 1;
    reject(&t, &w_fund(100));
}

#[test]
fn funding_rejects_wrong_collateral_asset() {
    let mut t = funding_tx(2, 200);
    t.outputs[2].asset = SA;
    reject(&t, &w_fund(100));
}

// ---------- cancellation ----------

#[test]
fn cancellation_change_true_accepts() {
    let t = tx(vec![inp(CA, 400)], vec![out(CA, 200), burn(OA, 2), burn(GA, 2)]);
    accept(&t, &w_cancel(true, 2, 200));
}

#[test]
fn cancellation_change_false_accepts_burns_at_0_and_1() {
    let t = tx(vec![inp(CA, 200)], vec![burn(OA, 2), burn(GA, 2)]);
    accept(&t, &w_cancel(false, 2, 200));
}

#[test]
fn cancellation_zero_quantities_accepted() {
    let t = tx(vec![inp(CA, 0)], vec![burn(OA, 0), burn(GA, 0)]);
    accept(&t, &w_cancel(false, 0, 0));
}

#[test]
fn cancellation_does_not_compare_input_asset_to_collateral() {
    // Withdrawal helper reads the explicit input asset but does not compare it to CA.
    let t = tx(vec![inp(SA, 400)], vec![out(CA, 200), burn(OA, 2), burn(GA, 2)]);
    accept(&t, &w_cancel(true, 2, 200));
}

#[test]
fn cancellation_rejects_change_false_with_residual() {
    let t = tx(vec![inp(CA, 300)], vec![burn(OA, 2), burn(GA, 2)]);
    reject(&t, &w_cancel(false, 2, 200));
}

#[test]
fn cancellation_rejects_change_borrow() {
    let t = tx(vec![inp(CA, 100)], vec![out(CA, 0), burn(OA, 2), burn(GA, 2)]);
    reject(&t, &w_cancel(true, 2, 200));
}

#[test]
fn cancellation_rejects_change_script_mismatch() {
    let t = tx(vec![inp(CA, 400)], vec![out_script(CA, 200, script_other()), burn(OA, 2), burn(GA, 2)]);
    reject(&t, &w_cancel(true, 2, 200));
}

#[test]
fn cancellation_rejects_missing_option_burn() {
    let t = tx(vec![inp(CA, 400)], vec![out(CA, 200), out(OA, 2), burn(GA, 2)]);
    reject(&t, &w_cancel(true, 2, 200));
}

#[test]
fn cancellation_rejects_nonzero_current_index() {
    let mut t = tx(vec![inp(CA, 400), inp(CA, 1)], vec![out(CA, 200), burn(OA, 2), burn(GA, 2)]);
    t.index = 1;
    reject(&t, &w_cancel(true, 2, 200));
}

#[test]
fn cancellation_rejects_ratio_mismatch() {
    let t = tx(vec![inp(CA, 400)], vec![out(CA, 200), burn(OA, 3), burn(GA, 3)]);
    reject(&t, &w_cancel(true, 3, 200));
}

#[test]
fn cancellation_rejects_wrong_burn_amount() {
    let t = tx(vec![inp(CA, 200)], vec![burn(OA, 2), burn(GA, 1)]);
    reject(&t, &w_cancel(false, 2, 200));
}

#[test]
fn zero_denominator_passes_only_zero_quantities() {
    // With COLLATERAL_PER_CONTRACT = 0, exact_ratio(a,0,n) passes only when a=0 and n=0.
    let ov = [("COLLATERAL_PER_CONTRACT", "0".to_string())];
    let zero_t = tx(vec![inp(CA, 0)], vec![burn(OA, 0), burn(GA, 0)]);
    assert!(evaluate(&zero_t, &w_cancel(false, 0, 0), &ov).is_ok());
    let one_t = tx(vec![inp(CA, 5)], vec![burn(OA, 1), burn(GA, 1)]);
    assert!(evaluate(&one_t, &w_cancel(false, 1, 5), &ov).is_err());
}

// ---------- exercise ----------

fn exercise_tx(locktime: u32, s: u64) -> Tx {
    let mut t = tx(vec![inp(CA, 200)], vec![out(CA, 0), burn(OA, 2), out(SA, s)]);
    t.locktime = locktime;
    t
}

#[test]
fn exercise_change_true_accepts_at_start() {
    accept(&exercise_tx(START + 400, 100), &w_exercise(true, 2, 200, 100));
}

#[test]
fn exercise_accepts_after_expiry_no_upper_bound() {
    accept(&exercise_tx(EXPIRY + 400, 100), &w_exercise(true, 2, 200, 100));
}

#[test]
fn exercise_change_false_accepts() {
    let t = tx(vec![inp(CA, 200)], vec![burn(OA, 2), out(SA, 100)]);
    accept(&t, &w_exercise(false, 2, 200, 100));
}

#[test]
fn exercise_rejects_before_start() {
    reject(&exercise_tx(START - 50, 100), &w_exercise(true, 2, 200, 100));
}

#[test]
fn exercise_rejects_settlement_ratio() {
    reject(&exercise_tx(START + 400, 90), &w_exercise(true, 2, 200, 90));
}

#[test]
fn exercise_rejects_settlement_script_mismatch() {
    let mut t = exercise_tx(START + 400, 100);
    t.outputs[2].script = script_other();
    reject(&t, &w_exercise(true, 2, 200, 100));
}

#[test]
fn exercise_rejects_missing_option_burn() {
    let mut t = exercise_tx(START + 400, 100);
    t.outputs[1] = out(OA, 2);
    reject(&t, &w_exercise(true, 2, 200, 100));
}

#[test]
fn exercise_rejects_change_false_withdrawal_mismatch() {
    let t = tx(vec![inp(CA, 200)], vec![burn(OA, 2), out(SA, 100)]);
    reject(&t, &w_exercise(false, 2, 199, 100));
}

// ---------- settlement claim ----------

fn settle_tx(locktime: u32) -> Tx {
    let mut t = tx(vec![inp(SA, 100)], vec![out(SA, 0), burn(GA, 2)]);
    t.locktime = locktime;
    t
}

#[test]
fn settlement_claim_accepts_at_start() {
    accept(&settle_tx(START + 400), &w_settle(true, 2, 100));
}

#[test]
fn settlement_claim_rejects_without_time_lock() {
    reject(&settle_tx(0), &w_settle(true, 2, 100));
}

#[test]
fn settlement_claim_rejects_missing_grantor_burn() {
    let t = tx(vec![inp(SA, 100)], vec![out(SA, 0), out(GA, 2)]);
    let mut t = t;
    t.locktime = START + 400;
    reject(&t, &w_settle(true, 2, 100));
}

#[test]
fn settlement_claim_rejects_ratio_mismatch() {
    let t = tx(vec![inp(SA, 90)], vec![out(SA, 0), burn(GA, 2)]);
    let mut t = t;
    t.locktime = START + 400;
    reject(&t, &w_settle(true, 2, 90));
}

#[test]
fn settlement_claim_change_false_accepts() {
    let t = tx(vec![inp(SA, 100)], vec![burn(GA, 2)]);
    let mut t = t;
    t.locktime = START + 400;
    accept(&t, &w_settle(false, 2, 100));
}

// ---------- expiry reclaim ----------

fn expiry_tx(locktime: u32) -> Tx {
    let mut t = tx(vec![inp(CA, 200)], vec![out(CA, 0), burn(GA, 2)]);
    t.locktime = locktime;
    t
}

#[test]
fn expiry_accepts_at_or_after_expiry() {
    accept(&expiry_tx(EXPIRY), &w_expiry(true, 2, 200));
    accept(&expiry_tx(EXPIRY + 400), &w_expiry(true, 2, 200));
}

#[test]
fn expiry_rejects_before_expiry() {
    reject(&expiry_tx(EXPIRY - 1), &w_expiry(true, 2, 200));
}

#[test]
fn expiry_rejects_missing_grantor_burn() {
    let mut t = expiry_tx(EXPIRY + 400);
    t.outputs[1] = out(GA, 2);
    reject(&t, &w_expiry(true, 2, 200));
}

#[test]
fn expiry_change_false_accepts() {
    let mut t = tx(vec![inp(CA, 200)], vec![burn(GA, 2)]);
    t.locktime = EXPIRY + 400;
    accept(&t, &w_expiry(false, 2, 200));
}

#[test]
fn expiry_rejects_ratio_mismatch() {
    let mut t = tx(vec![inp(CA, 200)], vec![out(CA, 0), burn(GA, 3)]);
    t.locktime = EXPIRY + 400;
    reject(&t, &w_expiry(true, 3, 200));
}
