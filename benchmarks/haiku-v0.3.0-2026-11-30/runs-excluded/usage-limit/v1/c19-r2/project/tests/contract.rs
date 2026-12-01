//! Offline execution tests for the five-branch collateral-backed option covenant.
//! Each test instantiates `simf/contract.simf` with fixed deployment parameters,
//! builds an Elements transaction environment with explicit inputs/outputs,
//! satisfies the branch witness, and runs the program in the BitMachine.
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential, Script};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::BitMachine;
use simplex::simplicityhl::{
    Arguments, TemplateAst, UnstableFeatures, Value, WitnessNameToValueMap, WitnessValues,
};
use std::{collections::HashMap, sync::Arc};

const SOURCE: &str = include_str!("../simf/contract.simf");

const START_TIME: u32 = 1_700_000_000;
const EXPIRY_TIME: u32 = 1_800_000_000;
const COLL_PER: u64 = 100;
const SETT_PER: u64 = 50;

// Asset ID tags (each asset is 32 bytes of the tag).
const COLL: u8 = 0xc1;
const SETT: u8 = 0x5e;
const OPT: u8 = 0x0a;
const GR: u8 = 0x0b;
const OPT_TOK: u8 = 0x0c;
const GR_TOK: u8 = 0x0d;
// Script tags.
const S: u8 = 0x51; // covenant script
const OTHER: u8 = 0x52; // unconstrained script
const BURN: u8 = 0x6a; // OP_RETURN: null datum output (burn)

fn h(tag: u8) -> String {
    format!("0x{}", format!("{tag:02x}").repeat(32))
}

fn params() -> Vec<(&'static str, String)> {
    vec![
        ("START_TIME", START_TIME.to_string()),
        ("EXPIRY_TIME", EXPIRY_TIME.to_string()),
        ("COLLATERAL_ASSET_ID", h(COLL)),
        ("SETTLEMENT_ASSET_ID", h(SETT)),
        ("OPTION_ASSET_ID", h(OPT)),
        ("GRANTOR_ASSET_ID", h(GR)),
        ("OPTION_REISSUANCE_TOKEN_ID", h(OPT_TOK)),
        ("GRANTOR_REISSUANCE_TOKEN_ID", h(GR_TOK)),
        ("COLLATERAL_PER_CONTRACT", COLL_PER.to_string()),
        ("SETTLEMENT_PER_CONTRACT", SETT_PER.to_string()),
    ]
}

struct In {
    asset: u8,
    amount: u64,
    script: u8,
    issued: Option<u64>,
}

struct Out {
    asset: u8,
    amount: u64,
    script: u8,
}

fn inp(asset: u8, amount: u64, script: u8) -> In {
    In { asset, amount, script, issued: None }
}

fn issuing(asset: u8, amount: u64, script: u8, issued: u64) -> In {
    In { asset, amount, script, issued: Some(issued) }
}

fn out(asset: u8, amount: u64, script: u8) -> Out {
    Out { asset, amount, script }
}

fn run(index: usize, locktime: u32, inputs: &[In], outputs: &[Out], witness: &str) -> Result<(), String> {
    let template = TemplateAst::new_with_unstable(
        SOURCE,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| format!("compile: {e}"))?;

    let supplied = params();
    let mut arguments = HashMap::new();
    for (name, ty) in template.parameters().iter() {
        let text = supplied
            .iter()
            .find(|(k, _)| *k == name.as_str())
            .map(|(_, v)| v.clone())
            .ok_or_else(|| format!("missing parameter {name}"))?;
        let value = Value::parse_from_str(&text, ty).map_err(|e| format!("arguments: {e}"))?;
        arguments.insert(name.clone(), value);
    }
    let program = template
        .instantiate(Arguments::from_map(arguments), false)
        .map_err(|e| format!("arguments: {e}"))?;

    let mut witnesses = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        let value = Value::parse_from_str(witness, ty).map_err(|e| format!("witness-parsing: {e}"))?;
        witnesses.insert(name.clone(), value);
    }
    let satisfied = program
        .satisfy(WitnessValues::from_map(witnesses))
        .map_err(|e| format!("satisfaction: {e}"))?;

    let tx_inputs: Vec<elements::TxIn> = inputs
        .iter()
        .map(|i| elements::TxIn {
            sequence: elements::Sequence(0xffff_fffe),
            asset_issuance: match i.issued {
                None => elements::AssetIssuance::default(),
                Some(n) => elements::AssetIssuance {
                    amount: confidential::Value::Explicit(n),
                    ..Default::default()
                },
            },
            ..Default::default()
        })
        .collect();
    let tx_outputs: Vec<elements::TxOut> = outputs
        .iter()
        .map(|o| elements::TxOut {
            asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array([o.asset; 32])),
            value: confidential::Value::Explicit(o.amount),
            script_pubkey: Script::from(vec![o.script]),
            ..Default::default()
        })
        .collect();
    let utxos: Vec<ElementsUtxo> = inputs
        .iter()
        .map(|i| ElementsUtxo {
            script_pubkey: Script::from(vec![i.script]),
            asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array([i.asset; 32])),
            value: confidential::Value::Explicit(i.amount),
        })
        .collect();
    let tx = elements::Transaction {
        version: 2,
        lock_time: elements::LockTime::from_consensus(locktime),
        input: tx_inputs,
        output: tx_outputs,
    };
    let mut ctrl = vec![0xbe];
    ctrl.extend(hex_decode("50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0"));
    let env = ElementsEnv::new(
        Arc::new(tx),
        utxos,
        index as u32,
        program.commit().cmr(),
        elements::taproot::ControlBlock::from_slice(&ctrl).map_err(|e| format!("ctrl: {e}"))?,
        None,
        elements::BlockHash::from_byte_array([0; 32]),
    );
    let redeem = satisfied
        .redeem()
        .prune(&env)
        .map_err(|e| format!("execution: {e}"))?;
    let mut machine = BitMachine::for_program(&redeem).map_err(|e| format!("execution: {e}"))?;
    machine.exec(&redeem, &env).map_err(|e| format!("execution: {e}"))?;
    Ok(())
}

fn hex_decode(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn w(i: u8) -> String {
    h(i)
}

// Witness builders. Branch = Either<Either<Funding, Either<Exercise, Withdraw>>, Either<Withdraw, Withdraw>>.
fn funding_w(expected: u64) -> String {
    let a = w(0x11);
    format!("Left(Left(({expected}, {a}, {a}, {a}, {a}, {a}, {a}, {a}, {a})))")
}
fn exercise_w(change: bool, n: u64, c: u64, s: u64) -> String {
    format!("Left(Right(Left(({change}, {n}, {c}, {s}))))")
}
fn settlement_w(change: bool, n: u64, s: u64) -> String {
    format!("Left(Right(Right(({change}, {n}, {s}))))")
}
fn expiry_w(change: bool, n: u64, c: u64) -> String {
    format!("Right(Left(({change}, {n}, {c})))")
}
fn cancel_w(change: bool, n: u64, c: u64) -> String {
    format!("Right(Right(({change}, {n}, {c})))")
}

/// Runs a spend and returns Ok on acceptance.
fn accept(index: usize, locktime: u32, inputs: &[In], outputs: &[Out], witness: &str) {
    if let Err(e) = run(index, locktime, inputs, outputs, witness) {
        panic!("expected acceptance, got: {e}");
    }
}

/// Runs a spend and requires a execution-stage rejection (not a build/witness error).
fn reject(index: usize, locktime: u32, inputs: &[In], outputs: &[Out], witness: &str) {
    match run(index, locktime, inputs, outputs, witness) {
        Ok(()) => panic!("expected rejection, but the spend was accepted"),
        Err(e) => assert!(e.starts_with("execution:"), "unexpected failure stage: {e}"),
    }
}

// ---------------- Funding ----------------
// n = 5 option/grantor contracts: collateral 500 (=5*100), settlement 250 (=5*50).
fn funding_inputs(n_in0: u64, n_in1: u64) -> Vec<In> {
    vec![
        issuing(OPT_TOK, 1, S, n_in0),
        issuing(GR_TOK, 1, S, n_in1),
    ]
}

fn funding_outputs(coll: u64, n: u64) -> Vec<Out> {
    vec![
        out(OPT_TOK, 1, S),
        out(GR_TOK, 1, S),
        out(COLL, coll, S),
        out(OPT, n, OTHER),
        out(GR, n, OTHER),
    ]
}

#[test]
fn funding_accepts_index0() {
    accept(0, 0, &funding_inputs(5, 5), &funding_outputs(500, 5), &funding_w(250));
}

#[test]
fn funding_accepts_index1() {
    accept(1, 0, &funding_inputs(5, 5), &funding_outputs(500, 5), &funding_w(250));
}

#[test]
fn funding_accepts_zero_contracts() {
    accept(0, 0, &funding_inputs(0, 0), &funding_outputs(0, 0), &funding_w(0));
}

#[test]
fn funding_rejects_settlement_not_exact_ratio() {
    reject(0, 0, &funding_inputs(5, 5), &funding_outputs(500, 5), &funding_w(251));
}

#[test]
fn funding_rejects_collateral_not_exact_ratio() {
    reject(0, 0, &funding_inputs(5, 5), &funding_outputs(501, 5), &funding_w(250));
}

#[test]
fn funding_rejects_issuance_mismatch() {
    reject(0, 0, &funding_inputs(5, 4), &funding_outputs(500, 5), &funding_w(250));
}

#[test]
fn funding_rejects_wrong_reissuance_token_asset() {
    let inputs = vec![issuing(GR, 1, S, 5), issuing(GR_TOK, 1, S, 5)];
    reject(0, 0, &inputs, &funding_outputs(500, 5), &funding_w(250));
}

#[test]
fn funding_rejects_reissuance_amount_not_one() {
    let inputs = vec![issuing(OPT_TOK, 2, S, 5), issuing(GR_TOK, 1, S, 5)];
    reject(0, 0, &inputs, &funding_outputs(500, 5), &funding_w(250));
}

#[test]
fn funding_rejects_script_mismatch_on_grantor_output() {
    let mut outs = funding_outputs(500, 5);
    outs[1].script = OTHER;
    reject(0, 0, &funding_inputs(5, 5), &outs, &funding_w(250));
}

#[test]
fn funding_rejects_wrong_index() {
    let mut inputs = funding_inputs(5, 5);
    inputs.push(inp(COLL, 1, OTHER));
    reject(2, 0, &inputs, &funding_outputs(500, 5), &funding_w(250));
}

// ---------------- Cancellation ----------------
#[test]
fn cancellation_change_accepts() {
    let inputs = vec![inp(COLL, 1000, S)];
    let outs = vec![out(COLL, 500, S), out(OPT, 5, BURN), out(GR, 5, BURN)];
    accept(0, 0, &inputs, &outs, &cancel_w(true, 5, 500));
}

#[test]
fn cancellation_no_change_accepts() {
    let inputs = vec![inp(COLL, 500, S)];
    let outs = vec![out(OPT, 5, BURN), out(GR, 5, BURN)];
    accept(0, 0, &inputs, &outs, &cancel_w(false, 5, 500));
}

#[test]
fn cancellation_rejects_no_change_mismatch() {
    let inputs = vec![inp(COLL, 500, S)];
    let outs = vec![out(OPT, 4, BURN), out(GR, 4, BURN)];
    reject(0, 0, &inputs, &outs, &cancel_w(false, 4, 400));
}

#[test]
fn cancellation_rejects_wrong_change_amount() {
    let inputs = vec![inp(COLL, 1000, S)];
    let outs = vec![out(COLL, 499, S), out(OPT, 5, BURN), out(GR, 5, BURN)];
    reject(0, 0, &inputs, &outs, &cancel_w(true, 5, 500));
}

#[test]
fn cancellation_rejects_burn_not_null_datum() {
    let inputs = vec![inp(COLL, 1000, S)];
    let outs = vec![out(COLL, 500, S), out(OPT, 5, S), out(GR, 5, BURN)];
    reject(0, 0, &inputs, &outs, &cancel_w(true, 5, 500));
}

#[test]
fn cancellation_rejects_collateral_not_exact_ratio() {
    let inputs = vec![inp(COLL, 501, S)];
    let outs = vec![out(OPT, 5, BURN), out(GR, 5, BURN)];
    reject(0, 0, &inputs, &outs, &cancel_w(false, 5, 501));
}

#[test]
fn cancellation_rejects_non_zero_input_index() {
    let inputs = vec![inp(COLL, 1000, S), inp(COLL, 1000, S)];
    let outs = vec![out(COLL, 500, S), out(OPT, 5, BURN), out(GR, 5, BURN)];
    reject(1, 0, &inputs, &outs, &cancel_w(true, 5, 500));
}

// ---------------- Exercise (time-locked to START_TIME) ----------------
#[test]
fn exercise_change_accepts_at_start() {
    let inputs = vec![inp(COLL, 1000, S)];
    let outs = vec![out(COLL, 500, S), out(OPT, 5, BURN), out(SETT, 250, S)];
    accept(0, START_TIME, &inputs, &outs, &exercise_w(true, 5, 500, 250));
}

#[test]
fn exercise_no_change_accepts_after_start() {
    let inputs = vec![inp(COLL, 500, S)];
    let outs = vec![out(OPT, 5, BURN), out(SETT, 250, S)];
    accept(0, START_TIME + 10, &inputs, &outs, &exercise_w(false, 5, 500, 250));
}

#[test]
fn exercise_rejects_before_start_time() {
    let inputs = vec![inp(COLL, 1000, S)];
    let outs = vec![out(COLL, 500, S), out(OPT, 5, BURN), out(SETT, 250, S)];
    reject(0, START_TIME - 1, &inputs, &outs, &exercise_w(true, 5, 500, 250));
}

#[test]
fn exercise_rejects_settlement_not_exact_ratio() {
    let inputs = vec![inp(COLL, 1000, S)];
    let outs = vec![out(COLL, 500, S), out(OPT, 5, BURN), out(SETT, 249, S)];
    reject(0, START_TIME, &inputs, &outs, &exercise_w(true, 5, 500, 249));
}

#[test]
fn exercise_rejects_settlement_script_not_input_script() {
    let inputs = vec![inp(COLL, 1000, S)];
    let outs = vec![out(COLL, 500, S), out(OPT, 5, BURN), out(SETT, 250, OTHER)];
    reject(0, START_TIME, &inputs, &outs, &exercise_w(true, 5, 500, 250));
}

#[test]
fn exercise_rejects_missing_option_burn() {
    let inputs = vec![inp(COLL, 1000, S)];
    let outs = vec![out(COLL, 500, S), out(OPT, 5, S), out(SETT, 250, S)];
    reject(0, START_TIME, &inputs, &outs, &exercise_w(true, 5, 500, 250));
}

// ---------------- Settlement claim (time-locked to START_TIME) ----------------
#[test]
fn settlement_full_claim_accepts_zero_change() {
    let inputs = vec![inp(SETT, 250, S)];
    let outs = vec![out(SETT, 0, S), out(GR, 5, BURN)];
    accept(0, START_TIME, &inputs, &outs, &settlement_w(true, 5, 250));
}

#[test]
fn settlement_partial_claim_accepts_with_change() {
    let inputs = vec![inp(SETT, 250, S)];
    let outs = vec![out(SETT, 150, S), out(GR, 2, BURN)];
    accept(0, START_TIME, &inputs, &outs, &settlement_w(true, 2, 100));
}

#[test]
fn settlement_no_change_accepts() {
    let inputs = vec![inp(SETT, 250, S)];
    let outs = vec![out(GR, 5, BURN)];
    accept(0, START_TIME, &inputs, &outs, &settlement_w(false, 5, 250));
}

#[test]
fn settlement_rejects_wrong_change() {
    let inputs = vec![inp(SETT, 250, S)];
    let outs = vec![out(SETT, 149, S), out(GR, 2, BURN)];
    reject(0, START_TIME, &inputs, &outs, &settlement_w(true, 2, 100));
}

#[test]
fn settlement_rejects_before_start_time() {
    let inputs = vec![inp(SETT, 250, S)];
    let outs = vec![out(SETT, 0, S), out(GR, 5, BURN)];
    reject(0, START_TIME - 1, &inputs, &outs, &settlement_w(true, 5, 250));
}

#[test]
fn settlement_rejects_not_exact_ratio() {
    let inputs = vec![inp(SETT, 251, S)];
    let outs = vec![out(SETT, 1, S), out(GR, 5, BURN)];
    reject(0, START_TIME, &inputs, &outs, &settlement_w(true, 5, 251));
}

// ---------------- Expiry reclaim (time-locked to EXPIRY_TIME) ----------------
#[test]
fn expiry_no_change_accepts_at_expiry() {
    let inputs = vec![inp(COLL, 500, S)];
    let outs = vec![out(GR, 5, BURN)];
    accept(0, EXPIRY_TIME, &inputs, &outs, &expiry_w(false, 5, 500));
}

#[test]
fn expiry_change_accepts() {
    let inputs = vec![inp(COLL, 1000, S)];
    let outs = vec![out(COLL, 500, S), out(GR, 5, BURN)];
    accept(0, EXPIRY_TIME + 1, &inputs, &outs, &expiry_w(true, 5, 500));
}

#[test]
fn expiry_rejects_before_expiry_time() {
    let inputs = vec![inp(COLL, 500, S)];
    let outs = vec![out(GR, 5, BURN)];
    reject(0, START_TIME, &inputs, &outs, &expiry_w(false, 5, 500));
}

#[test]
fn expiry_rejects_wrong_burn_asset() {
    let inputs = vec![inp(COLL, 500, S)];
    let outs = vec![out(OPT, 5, BURN)];
    reject(0, EXPIRY_TIME, &inputs, &outs, &expiry_w(false, 5, 500));
}

#[test]
fn expiry_rejects_collateral_not_exact_ratio() {
    let inputs = vec![inp(COLL, 501, S)];
    let outs = vec![out(GR, 5, BURN)];
    reject(0, EXPIRY_TIME, &inputs, &outs, &expiry_w(false, 5, 501));
}
