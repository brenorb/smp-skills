//! Offline Simplicity execution harness, adapted from the bundled fixture so that a
//! transaction can carry several inputs and outputs with explicit assets, amounts and
//! script hashes. It contains no policy expectations.
#![allow(dead_code)]
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential, hashes::sha256};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{bitcoin::secp256k1, BitMachine, Cmr};
use simplex::simplicityhl::{
    Arguments, TemplateAst, UnstableFeatures, Value, WitnessNameToValueMap, WitnessValues,
};
use std::{collections::HashMap, sync::Arc};

/// One spent output. `script` is the raw scriptPubKey; the program sees its SHA256 hash.
#[derive(Clone, Debug)]
pub struct Input {
    pub script: Vec<u8>,
    pub asset: [u8; 32],
    pub amount: u64,
    pub sequence: u32,
}

/// One created output, always explicit (asset and value are not confidential).
#[derive(Clone, Debug)]
pub struct Output {
    pub script: Vec<u8>,
    pub asset: [u8; 32],
    pub amount: u64,
}

/// Transaction fields and the environment index the program executes at.
#[derive(Clone, Debug)]
pub struct Tx {
    pub version: u32,
    pub locktime: u32,
    pub inputs: Vec<Input>,
    pub outputs: Vec<Output>,
    pub current_index: u32,
    /// If set, this output's script is replaced after signing, so the signature must fail.
    pub mutate_output_script: Option<usize>,
}

impl Tx {
    pub fn new(inputs: Vec<Input>, outputs: Vec<Output>) -> Self {
        Self {
            version: 2,
            locktime: 0,
            inputs,
            outputs,
            current_index: 0,
            mutate_output_script: None,
        }
    }
}

pub type Kv = (String, String);

pub fn kv(key: &str, value: impl ToString) -> Kv {
    (key.to_string(), value.to_string())
}

fn environment(cmr: Cmr, tx: &Tx, mutated: bool) -> ElementsEnv<Arc<elements::Transaction>> {
    let inputs = tx
        .inputs
        .iter()
        .map(|i| elements::TxIn {
            sequence: elements::Sequence(i.sequence),
            ..Default::default()
        })
        .collect();
    let utxos = tx
        .inputs
        .iter()
        .map(|i| ElementsUtxo {
            script_pubkey: elements::Script::from(i.script.clone()),
            asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array(i.asset)),
            value: confidential::Value::Explicit(i.amount),
        })
        .collect();
    let outputs = tx
        .outputs
        .iter()
        .enumerate()
        .map(|(n, o)| {
            let script = if mutated && tx.mutate_output_script == Some(n) {
                vec![0x6a, 0x6b]
            } else {
                o.script.clone()
            };
            elements::TxOut {
                script_pubkey: elements::Script::from(script),
                asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array(o.asset)),
                value: confidential::Value::Explicit(o.amount),
                ..Default::default()
            }
        })
        .collect();
    let transaction = elements::Transaction {
        version: tx.version,
        lock_time: elements::LockTime::from_consensus(tx.locktime),
        input: inputs,
        output: outputs,
    };
    let mut ctrl = vec![0xbe];
    ctrl.extend(
        hex::decode("50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0").unwrap(),
    );
    ElementsEnv::new(
        Arc::new(transaction),
        utxos,
        tx.current_index,
        cmr,
        elements::taproot::ControlBlock::from_slice(&ctrl).unwrap(),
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

/// SHA256 of a deterministic test key's 32-byte x-only encoding (indices 1 through 8).
pub fn pubkey_hash(index: usize) -> String {
    assert!((1..=8).contains(&index), "fixture key index must be 1 through 8");
    let key = keys()[index - 1].x_only_public_key().0.serialize();
    format!("0x{}", sha256::Hash::hash(&key))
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

fn evaluate_inner(
    template: &TemplateAst,
    arguments: &HashMap<String, String>,
    witnesses: &HashMap<String, String>,
    tx: &Tx,
) -> Result<(), String> {
    let keys = keys();
    let mut parsed_arguments = HashMap::new();
    for (name, ty) in template.parameters().iter() {
        let text = arguments
            .get(name.as_str())
            .map(String::as_str)
            .ok_or_else(|| format!("arguments: missing argument {name}"))?;
        let value = Value::parse_from_str(&replace(text, &keys, &[]), ty)
            .map_err(|e| format!("arguments: {e}"))?;
        parsed_arguments.insert(name.clone(), value);
    }
    let program = template
        .instantiate(Arguments::from_map(parsed_arguments), false)
        .map_err(|e| format!("arguments: {e}"))?;
    let signing_env = environment(program.commit().cmr(), tx, false);
    let hash = signing_env.c_tx_env().sighash_all().to_byte_array();
    let message = secp256k1::Message::from_digest(hash);
    let secp = secp256k1::Secp256k1::new();
    let signatures: Vec<_> = keys
        .iter()
        .map(|key| format!("0x{}", secp.sign_schnorr_no_aux_rand(&message, key)))
        .collect();
    let mut values = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        if let Some(text) = witnesses.get(name.as_str()) {
            values.insert(
                name.clone(),
                Value::parse_from_str(&replace(text, &keys, &signatures), ty)
                    .map_err(|e| format!("witness-parsing: {e}"))?,
            );
        }
    }
    let satisfied = program
        .satisfy(WitnessValues::from_map(values))
        .map_err(|e| format!("satisfaction: {e}"))?;
    let env = environment(program.commit().cmr(), tx, tx.mutate_output_script.is_some());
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

/// Instantiates `source` with `arguments`, satisfies it with `witnesses` and executes it
/// in the transaction `tx`. Returns `Ok(())` only if the program accepts.
pub fn evaluate(
    source: &str,
    arguments: &[Kv],
    witnesses: &[Kv],
    tx: &Tx,
) -> Result<(), Failure> {
    let template = TemplateAst::new_with_unstable(
        source,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| Failure {
        stage: "compilation",
        message: e.to_string(),
    })?;
    let to_map = |values: &[Kv]| -> HashMap<String, String> { values.iter().cloned().collect() };
    evaluate_inner(&template, &to_map(arguments), &to_map(witnesses), tx).map_err(|message| {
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
