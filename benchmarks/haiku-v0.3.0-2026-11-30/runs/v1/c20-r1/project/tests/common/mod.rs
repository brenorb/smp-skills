//! Offline execution harness for the collateral offer covenant.
//!
//! Adapted from the generic single-input fixture: this version builds a real Elements
//! transaction with several explicit inputs and outputs (asset, amount, script tag), so the
//! covenant's output and input-script predicates are exercised. Signatures are real BIP340
//! signatures over the environment's `sighash_all`, made with deterministic test keys.
#![allow(dead_code)]
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{bitcoin::secp256k1, BitMachine, Cmr};
use simplex::simplicityhl::{
    Arguments, TemplateAst, UnstableFeatures, Value, WitnessNameToValueMap, WitnessValues,
};
use std::{collections::HashMap, sync::Arc};

pub const SOURCE: &str = include_str!("../../simf/contract.simf");

// Deployment parameters fixed for these tests.
pub const COLL: [u8; 32] = [0x11; 32];
pub const PREM: [u8; 32] = [0x22; 32];
pub const SETTLE: [u8; 32] = [0x33; 32];
/// Settlement per collateral multiplier.
pub const M: u64 = 10;
/// Premium per collateral multiplier.
pub const P: u64 = 3;
/// Expiry as a absolute lock time (>= 500000000 means a time lock).
pub const EXPIRY: u32 = 1_700_000_000;

/// Explicit UTXO / output: script identified by `tag`, explicit asset and amount.
#[derive(Clone, Debug)]
pub struct Utxo {
    pub tag: u8,
    pub asset: [u8; 32],
    pub amount: u64,
}

pub fn u(tag: u8, asset: [u8; 32], amount: u64) -> Utxo {
    Utxo { tag, asset, amount }
}

#[derive(Clone, Debug)]
pub struct Tx {
    pub inputs: Vec<Utxo>,
    pub outputs: Vec<Utxo>,
    pub index: u32,
    pub locktime: u32,
    pub sequence: u32,
    pub version: u32,
}

impl Tx {
    pub fn new(inputs: Vec<Utxo>, outputs: Vec<Utxo>) -> Self {
        Self {
            inputs,
            outputs,
            index: 0,
            locktime: 0,
            sequence: 0xffff_fffe,
            version: 2,
        }
    }
}

pub fn hx(bytes: &[u8; 32]) -> String {
    format!("0x{}", hex::encode(bytes))
}

fn script(tag: u8) -> elements::Script {
    elements::Script::from(vec![0x51, tag])
}

fn control_block() -> elements::taproot::ControlBlock {
    let mut ctrl = vec![0xbe];
    ctrl.extend(
        hex::decode("50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0").unwrap(),
    );
    elements::taproot::ControlBlock::from_slice(&ctrl).unwrap()
}

fn environment(cmr: Cmr, tx: &Tx) -> ElementsEnv<Arc<elements::Transaction>> {
    let inputs = tx
        .inputs
        .iter()
        .map(|_| elements::TxIn {
            sequence: elements::Sequence(tx.sequence),
            ..Default::default()
        })
        .collect();
    let utxos: Vec<ElementsUtxo> = tx
        .inputs
        .iter()
        .map(|i| ElementsUtxo {
            script_pubkey: script(i.tag),
            asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array(i.asset)),
            value: confidential::Value::Explicit(i.amount),
        })
        .collect();
    let outputs = tx
        .outputs
        .iter()
        .map(|o| elements::TxOut {
            script_pubkey: script(o.tag),
            asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array(o.asset)),
            value: confidential::Value::Explicit(o.amount),
            ..Default::default()
        })
        .collect();
    let transaction = elements::Transaction {
        version: tx.version,
        lock_time: elements::LockTime::from_consensus(tx.locktime),
        input: inputs,
        output: outputs,
    };
    ElementsEnv::new(
        Arc::new(transaction),
        utxos,
        tx.index,
        cmr,
        control_block(),
        None,
        elements::BlockHash::from_byte_array([0; 32]),
    )
}

fn keys() -> Vec<secp256k1::Keypair> {
    let secp = secp256k1::Secp256k1::new();
    (1..=8)
        .map(|n| {
            let mut bytes = [0; 32];
            bytes[31] = n;
            let secret = secp256k1::SecretKey::from_slice(&bytes).unwrap();
            secp256k1::Keypair::from_secret_key(&secp, &secret)
        })
        .collect()
}

fn replace(text: &str, keys: &[secp256k1::Keypair], signatures: &[String]) -> String {
    let mut text = text.to_string();
    for (i, key) in keys.iter().enumerate() {
        text = text.replace(
            &format!("@PK{}", i + 1),
            &format!("0x{}", key.x_only_public_key().0),
        );
        if let Some(sig) = signatures.get(i) {
            text = text.replace(&format!("@SIG{}", i + 1), sig);
        }
    }
    text.replace("@INVALID", &format!("0x{}", "00".repeat(64)))
}

fn arguments(m: u64, p: u64) -> HashMap<String, String> {
    [
        ("COLLATERAL_ASSET", hx(&COLL)),
        ("PREMIUM_ASSET", hx(&PREM)),
        ("SETTLEMENT_ASSET", hx(&SETTLE)),
        ("COLLATERAL_PER_CONTRACT", m.to_string()),
        ("PREMIUM_PER_COLLATERAL", p.to_string()),
        ("EXPIRY_TIME", EXPIRY.to_string()),
        ("USER_PUBKEY", "@PK1".to_string()),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect()
}

fn evaluate_inner(
    template: &TemplateAst,
    branch: &str,
    user_sig: &str,
    tx: &Tx,
    m: u64,
    p: u64,
) -> Result<(), String> {
    let keys = keys();
    let supplied = arguments(m, p);
    let mut args = HashMap::new();
    for (name, ty) in template.parameters().iter() {
        let text = supplied
            .get(name.as_str())
            .ok_or_else(|| format!("arguments: missing argument {name}"))?;
        let value = Value::parse_from_str(&replace(text, &keys, &[]), ty)
            .map_err(|e| format!("arguments: {e}"))?;
        args.insert(name.clone(), value);
    }
    let program = template
        .instantiate(Arguments::from_map(args), false)
        .map_err(|e| format!("arguments: {e}"))?;
    let signing_env = environment(program.commit().cmr(), tx);
    let hash = signing_env.c_tx_env().sighash_all().to_byte_array();
    let message = secp256k1::Message::from_digest(hash);
    let secp = secp256k1::Secp256k1::new();
    let signatures: Vec<String> = keys
        .iter()
        .map(|key| format!("0x{}", secp.sign_schnorr_no_aux_rand(&message, key)))
        .collect();
    let mut witnesses = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        let text = match name.as_str() {
            "BRANCH" => branch,
            "USER_SIGHASH_ALL" => user_sig,
            _ => continue,
        };
        witnesses.insert(
            name.clone(),
            Value::parse_from_str(&replace(text, &keys, &signatures), ty)
                .map_err(|e| format!("witness-parsing: {e}"))?,
        );
    }
    let satisfied = program
        .satisfy(WitnessValues::from_map(witnesses))
        .map_err(|e| format!("satisfaction: {e}"))?;
    let env = environment(program.commit().cmr(), tx);
    let redeem = satisfied
        .redeem()
        .prune(&env)
        .map_err(|e| format!("execution: {e}"))?;
    let mut machine = BitMachine::for_program(&redeem).map_err(|e| format!("execution: {e}"))?;
    machine
        .exec(&redeem, &env)
        .map_err(|e| format!("execution: {e}"))?;
    Ok(())
}

#[derive(Debug)]
pub struct Failure {
    pub stage: &'static str,
    pub message: String,
}

/// Runs the covenant with `branch` (a SimplicityHL literal for `BRANCH`) and `user_sig`
/// (a `USER_SIGHASH_ALL` literal such as `@SIG1`, `@SIG2`, or `@INVALID`).
pub fn run(branch: &str, user_sig: &str, tx: &Tx) -> Result<(), Failure> {
    run_params(M, P, branch, user_sig, tx)
}

/// Same as `run`, but with overridden COLLATERAL_PER_CONTRACT (`m`) and PREMIUM_PER_COLLATERAL (`p`).
pub fn run_params(m: u64, p: u64, branch: &str, user_sig: &str, tx: &Tx) -> Result<(), Failure> {
    let template = TemplateAst::new_with_unstable(
        SOURCE,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| Failure {
        stage: "compilation",
        message: e.to_string(),
    })?;
    evaluate_inner(&template, branch, user_sig, tx, m, p).map_err(|message| {
        let stage = if message.starts_with("arguments:") {
            "arguments"
        } else if message.starts_with("witness-parsing:") {
            "witness-parsing"
        } else if message.starts_with("satisfaction:") {
            "satisfaction"
        } else {
            "execution"
        };
        Failure { stage, message }
    })
}
