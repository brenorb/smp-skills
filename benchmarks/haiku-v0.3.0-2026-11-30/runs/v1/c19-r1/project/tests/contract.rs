//! Offline execution tests for the five-branch option covenant.
//! Each case builds an Elements transaction environment (inputs, outputs, lock time),
//! instantiates the program with public parameters, satisfies the branch witness and
//! executes the pruned redeem node with the BitMachine.

use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{BitMachine, Cmr};
use simplex::simplicityhl::{
    Arguments, TemplateAst, UnstableFeatures, Value, WitnessNameToValueMap, WitnessValues,
};
use std::{collections::HashMap, sync::Arc};

const SOURCE: &str = include_str!("../simf/contract.simf");

const START: u32 = 1_700_000_000;
const EXPIRY: u32 = 1_800_000_000;

// Asset/token identifiers (single-byte patterns, expanded to 32 bytes).
const COLL: u8 = 0xC1;
const SETT: u8 = 0xC2;
const OPT: u8 = 0xB1;
const GRT: u8 = 0xB2;
const OPT_TOK: u8 = 0xA1;
const GRT_TOK: u8 = 0xA2;
const OTHER: u8 = 0xD0;

fn hex32(b: u8) -> String {
    format!("0x{}", [b; 32].iter().map(|x| format!("{x:02x}")).collect::<String>())
}

fn aid(b: u8) -> elements::AssetId {
    elements::AssetId::from_byte_array([b; 32])
}

// Deployment parameters, keyed by the names the program declares.
fn param(name: &str) -> Option<String> {
    Some(match name {
        "START_TIME" => START.to_string(),
        "EXPIRY_TIME" => EXPIRY.to_string(),
        "COLLATERAL_ASSET_ID" => hex32(COLL),
        "SETTLEMENT_ASSET_ID" => hex32(SETT),
        "OPTION_ASSET_ID" => hex32(OPT),
        "GRANTOR_ASSET_ID" => hex32(GRT),
        "OPTION_REISSUANCE_TOKEN_ID" => hex32(OPT_TOK),
        "GRANTOR_REISSUANCE_TOKEN_ID" => hex32(GRT_TOK),
        "COLLATERAL_PER_CONTRACT" => "100".to_string(),
        "SETTLEMENT_PER_CONTRACT" => "50".to_string(),
        _ => return None,
    })
}

// Covenant script, a second script for unconstrained destinations, and OP_RETURN for burns.
fn cov() -> elements::Script {
    elements::Script::from(vec![0x51])
}
fn other() -> elements::Script {
    elements::Script::from(vec![0x52])
}
fn burn() -> elements::Script {
    elements::Script::from(vec![0x6a])
}

#[derive(Clone)]
struct Inp {
    script: elements::Script,
    asset: u8,
    amount: u64,
    issuance: Option<u64>,
}

#[derive(Clone)]
struct Out {
    script: elements::Script,
    asset: u8,
    amount: u64,
}

struct Spec {
    inputs: Vec<Inp>,
    outputs: Vec<Out>,
    locktime: u32,
    sequence: u32,
    index: u32,
}

fn spec(inputs: Vec<Inp>, outputs: Vec<Out>, locktime: u32, index: u32) -> Spec {
    Spec { inputs, outputs, locktime, sequence: 0xffff_fffe, index }
}

fn cin(asset: u8, amount: u64) -> Inp {
    Inp { script: cov(), asset, amount, issuance: None }
}

fn cov_out(asset: u8, amount: u64) -> Out {
    Out { script: cov(), asset, amount }
}

fn burn_out(asset: u8, amount: u64) -> Out {
    Out { script: burn(), asset, amount }
}

fn environment(cmr: Cmr, s: &Spec) -> ElementsEnv<Arc<elements::Transaction>> {
    let inputs = s
        .inputs
        .iter()
        .map(|i| elements::TxIn {
            sequence: elements::Sequence(s.sequence),
            asset_issuance: match i.issuance {
                Some(n) => elements::AssetIssuance {
                    amount: confidential::Value::Explicit(n),
                    ..Default::default()
                },
                None => Default::default(),
            },
            ..Default::default()
        })
        .collect();
    let utxos = s
        .inputs
        .iter()
        .map(|i| ElementsUtxo {
            script_pubkey: i.script.clone(),
            asset: confidential::Asset::Explicit(aid(i.asset)),
            value: confidential::Value::Explicit(i.amount),
        })
        .collect();
    let outputs = s
        .outputs
        .iter()
        .map(|o| elements::TxOut {
            asset: confidential::Asset::Explicit(aid(o.asset)),
            value: confidential::Value::Explicit(o.amount),
            script_pubkey: o.script.clone(),
            ..Default::default()
        })
        .collect();
    let tx = elements::Transaction {
        version: 2,
        lock_time: elements::LockTime::from_consensus(s.locktime),
        input: inputs,
        output: outputs,
    };
    // Leaf version 0xbe followed by the internal key from the fixture's control block.
    let internal_key = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
    let mut ctrl = vec![0xbe];
    ctrl.extend((0..64).step_by(2).map(|i| u8::from_str_radix(&internal_key[i..i + 2], 16).unwrap()));
    ElementsEnv::new(
        Arc::new(tx),
        utxos,
        s.index,
        cmr,
        elements::taproot::ControlBlock::from_slice(&ctrl).unwrap(),
        None,
        elements::BlockHash::from_byte_array([0; 32]),
    )
}

type Res = Result<(), (&'static str, String)>;

fn run(s: &Spec, branch: &str) -> Res {
    let template = TemplateAst::new_with_unstable(
        SOURCE,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| ("compilation", e.to_string()))?;
    let mut arguments = HashMap::new();
    for (name, ty) in template.parameters().iter() {
        let text = param(name.as_str()).ok_or(("arguments", format!("missing {name}")))?;
        let value = Value::parse_from_str(&text, ty).map_err(|e| ("arguments", e.to_string()))?;
        arguments.insert(name.clone(), value);
    }
    let program = template
        .instantiate(Arguments::from_map(arguments), false)
        .map_err(|e| ("arguments", e.to_string()))?;
    let env = environment(program.commit().cmr(), s);
    let mut witnesses = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        if name.as_str() == "BRANCH" {
            let value =
                Value::parse_from_str(branch, ty).map_err(|e| ("witness-parsing", e.to_string()))?;
            witnesses.insert(name.clone(), value);
        }
    }
    let satisfied = program
        .satisfy(WitnessValues::from_map(witnesses))
        .map_err(|e| ("satisfaction", e.to_string()))?;
    let redeem = satisfied
        .redeem()
        .prune(&env)
        .map_err(|e| ("execution", e.to_string()))?;
    let mut machine =
        BitMachine::for_program(&redeem).map_err(|e| ("execution", e.to_string()))?;
    machine
        .exec(&redeem, &env)
        .map_err(|e| ("execution", e.to_string()))?;
    Ok(())
}

fn accept(s: &Spec, branch: &str) {
    if let Err((stage, msg)) = run(s, branch) {
        panic!("expected acceptance, failed at {stage}: {msg}");
    }
}

fn reject(s: &Spec, branch: &str) {
    match run(s, branch) {
        Ok(()) => panic!("expected rejection, but the program accepted"),
        Err((stage, msg)) => assert_eq!(stage, "execution", "rejected for a non-policy reason: {msg}"),
    }
}

// Branch witnesses: Either<Either<Funding, Either<Exercise, Settlement>>, Either<Expiry, Cancellation>>
fn zero() -> String {
    hex32(0)
}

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

fn expiry_w(change: bool, n: u64, c: u64) -> String {
    format!("Right(Left(({change}, {n}, {c})))")
}

fn cancel_w(change: bool, n: u64, c: u64) -> String {
    format!("Right(Right(({change}, {n}, {c})))")
}

// ---------- Cancellation ----------

#[test]
fn cancel_with_change_accepts() {
    let s = spec(vec![cin(COLL, 1000)], vec![cov_out(COLL, 800), burn_out(OPT, 2), burn_out(GRT, 2)], 0, 0);
    accept(&s, &cancel_w(true, 2, 200));
}

#[test]
fn cancel_with_zero_change_accepts() {
    let s = spec(vec![cin(COLL, 1000)], vec![cov_out(COLL, 0), burn_out(OPT, 10), burn_out(GRT, 10)], 0, 0);
    accept(&s, &cancel_w(true, 10, 1000));
}

#[test]
fn cancel_without_change_accepts() {
    let s = spec(vec![cin(COLL, 200)], vec![burn_out(OPT, 2), burn_out(GRT, 2)], 0, 0);
    accept(&s, &cancel_w(false, 2, 200));
}

#[test]
fn cancel_wrong_change_amount_rejects() {
    let s = spec(vec![cin(COLL, 1000)], vec![cov_out(COLL, 799), burn_out(OPT, 2), burn_out(GRT, 2)], 0, 0);
    reject(&s, &cancel_w(true, 2, 200));
}

#[test]
fn cancel_non_multiple_withdrawal_rejects() {
    let s = spec(vec![cin(COLL, 1000)], vec![cov_out(COLL, 750), burn_out(OPT, 2), burn_out(GRT, 2)], 0, 0);
    reject(&s, &cancel_w(true, 2, 250));
}

#[test]
fn cancel_option_burn_wrong_amount_rejects() {
    let s = spec(vec![cin(COLL, 1000)], vec![cov_out(COLL, 800), burn_out(OPT, 1), burn_out(GRT, 2)], 0, 0);
    reject(&s, &cancel_w(true, 2, 200));
}

#[test]
fn cancel_grantor_burn_wrong_asset_rejects() {
    let s = spec(vec![cin(COLL, 1000)], vec![cov_out(COLL, 800), burn_out(OPT, 2), burn_out(OPT, 2)], 0, 0);
    reject(&s, &cancel_w(true, 2, 200));
}

#[test]
fn cancel_non_null_burn_output_rejects() {
    let s = spec(vec![cin(COLL, 1000)], vec![cov_out(COLL, 800), cov_out(OPT, 2), burn_out(GRT, 2)], 0, 0);
    reject(&s, &cancel_w(true, 2, 200));
}

#[test]
fn cancel_change_script_mismatch_rejects() {
    let s = spec(
        vec![cin(COLL, 1000)],
        vec![Out { script: other(), asset: COLL, amount: 800 }, burn_out(OPT, 2), burn_out(GRT, 2)],
        0,
        0,
    );
    reject(&s, &cancel_w(true, 2, 200));
}

#[test]
fn cancel_withdrawal_exceeding_input_borrow_rejects() {
    let s = spec(vec![cin(COLL, 1000)], vec![cov_out(COLL, 0), burn_out(OPT, 12), burn_out(GRT, 12)], 0, 0);
    reject(&s, &cancel_w(true, 12, 1200));
}

#[test]
fn cancel_no_change_amount_mismatch_rejects() {
    let s = spec(vec![cin(COLL, 200)], vec![burn_out(OPT, 1), burn_out(GRT, 1)], 0, 0);
    reject(&s, &cancel_w(false, 1, 100));
}

#[test]
fn cancel_at_nonzero_index_rejects() {
    let s = spec(
        vec![cin(COLL, 1000), cin(COLL, 500)],
        vec![cov_out(COLL, 800), burn_out(OPT, 2), burn_out(GRT, 2)],
        0,
        1,
    );
    reject(&s, &cancel_w(true, 2, 200));
}

// ---------- Exercise ----------

#[test]
fn exercise_with_change_accepts() {
    let s = spec(
        vec![cin(COLL, 1000)],
        vec![cov_out(COLL, 800), burn_out(OPT, 2), cov_out(SETT, 100)],
        START,
        0,
    );
    accept(&s, &exercise_w(true, 2, 200, 100));
}

#[test]
fn exercise_without_change_accepts() {
    let s = spec(vec![cin(COLL, 200)], vec![burn_out(OPT, 2), cov_out(SETT, 100)], START, 0);
    accept(&s, &exercise_w(false, 2, 200, 100));
}

#[test]
fn exercise_before_start_time_rejects() {
    let s = spec(
        vec![cin(COLL, 1000)],
        vec![cov_out(COLL, 800), burn_out(OPT, 2), cov_out(SETT, 100)],
        START - 1,
        0,
    );
    reject(&s, &exercise_w(true, 2, 200, 100));
}

#[test]
fn exercise_settlement_wrong_script_rejects() {
    let s = spec(
        vec![cin(COLL, 1000)],
        vec![cov_out(COLL, 800), burn_out(OPT, 2), Out { script: other(), asset: SETT, amount: 100 }],
        START,
        0,
    );
    reject(&s, &exercise_w(true, 2, 200, 100));
}

#[test]
fn exercise_settlement_ratio_mismatch_rejects() {
    let s = spec(
        vec![cin(COLL, 1000)],
        vec![cov_out(COLL, 800), burn_out(OPT, 2), cov_out(SETT, 99)],
        START,
        0,
    );
    reject(&s, &exercise_w(true, 2, 200, 99));
}

#[test]
fn exercise_settlement_output_wrong_asset_rejects() {
    let s = spec(
        vec![cin(COLL, 1000)],
        vec![cov_out(COLL, 800), burn_out(OPT, 2), cov_out(COLL, 100)],
        START,
        0,
    );
    reject(&s, &exercise_w(true, 2, 200, 100));
}

// ---------- Settlement claim ----------

#[test]
fn settlement_with_zero_change_accepts() {
    let s = spec(vec![cin(SETT, 100)], vec![cov_out(SETT, 0), burn_out(GRT, 2)], START, 0);
    accept(&s, &settlement_w(true, 2, 100));
}

#[test]
fn settlement_without_change_accepts() {
    let s = spec(vec![cin(SETT, 100)], vec![burn_out(GRT, 2)], START, 0);
    accept(&s, &settlement_w(false, 2, 100));
}

#[test]
fn settlement_before_start_time_rejects() {
    let s = spec(vec![cin(SETT, 100)], vec![burn_out(GRT, 2)], START - 1, 0);
    reject(&s, &settlement_w(false, 2, 100));
}

#[test]
fn settlement_wrong_burn_asset_rejects() {
    let s = spec(vec![cin(SETT, 100)], vec![cov_out(SETT, 0), burn_out(OPT, 2)], START, 0);
    reject(&s, &settlement_w(true, 2, 100));
}

#[test]
fn settlement_ratio_mismatch_rejects() {
    let s = spec(vec![cin(SETT, 100)], vec![burn_out(GRT, 3)], START, 0);
    reject(&s, &settlement_w(false, 3, 100));
}

// ---------- Expiry reclaim ----------

#[test]
fn expiry_with_change_accepts_at_expiry_time() {
    let s = spec(vec![cin(COLL, 1000)], vec![cov_out(COLL, 800), burn_out(GRT, 2)], EXPIRY, 0);
    accept(&s, &expiry_w(true, 2, 200));
}

#[test]
fn expiry_without_change_accepts() {
    let s = spec(vec![cin(COLL, 200)], vec![burn_out(GRT, 2)], EXPIRY, 0);
    accept(&s, &expiry_w(false, 2, 200));
}

#[test]
fn expiry_before_expiry_time_rejects() {
    // START is a valid exercise lock but is below the expiry lock.
    let s = spec(vec![cin(COLL, 1000)], vec![cov_out(COLL, 800), burn_out(GRT, 2)], START, 0);
    reject(&s, &expiry_w(true, 2, 200));
}

#[test]
fn expiry_wrong_burn_asset_rejects() {
    let s = spec(vec![cin(COLL, 1000)], vec![cov_out(COLL, 800), burn_out(OPT, 2)], EXPIRY, 0);
    reject(&s, &expiry_w(true, 2, 200));
}

// ---------- Funding ----------

fn funding_spec(index: u32) -> Spec {
    let mut inputs = vec![
        Inp { script: cov(), asset: OPT_TOK, amount: 1, issuance: Some(2) },
        Inp { script: cov(), asset: GRT_TOK, amount: 1, issuance: Some(2) },
    ];
    if index == 2 {
        inputs.push(cin(COLL, 1));
    }
    spec(
        inputs,
        vec![
            cov_out(OPT_TOK, 1),
            cov_out(GRT_TOK, 1),
            cov_out(COLL, 200),
            Out { script: other(), asset: OPT, amount: 2 },
            Out { script: other(), asset: GRT, amount: 2 },
        ],
        0,
        index,
    )
}

#[test]
fn funding_at_index_zero_accepts() {
    accept(&funding_spec(0), &funding_w(100));
}

#[test]
fn funding_at_index_one_accepts() {
    accept(&funding_spec(1), &funding_w(100));
}

#[test]
fn funding_at_index_two_rejects() {
    reject(&funding_spec(2), &funding_w(100));
}

#[test]
fn funding_collateral_ratio_mismatch_rejects() {
    let mut s = funding_spec(0);
    s.outputs[2].amount = 150;
    reject(&s, &funding_w(100));
}

#[test]
fn funding_settlement_ratio_mismatch_rejects() {
    reject(&funding_spec(0), &funding_w(99));
}

#[test]
fn funding_issuance_mismatch_rejects() {
    let mut s = funding_spec(0);
    s.inputs[1].issuance = Some(3);
    reject(&s, &funding_w(100));
}

#[test]
fn funding_missing_issuance_rejects() {
    let mut s = funding_spec(0);
    s.inputs[0].issuance = None;
    reject(&s, &funding_w(100));
}

#[test]
fn funding_token_amount_not_one_rejects() {
    let mut s = funding_spec(0);
    s.inputs[0].amount = 2;
    reject(&s, &funding_w(100));
}

#[test]
fn funding_wrong_token_asset_rejects() {
    let mut s = funding_spec(0);
    s.outputs[0].asset = OTHER;
    reject(&s, &funding_w(100));
}

#[test]
fn funding_collateral_script_mismatch_rejects() {
    let mut s = funding_spec(0);
    s.outputs[2].script = other();
    reject(&s, &funding_w(100));
}

#[test]
fn funding_option_amount_mismatch_rejects() {
    let mut s = funding_spec(0);
    s.outputs[3].amount = 1;
    reject(&s, &funding_w(100));
}
