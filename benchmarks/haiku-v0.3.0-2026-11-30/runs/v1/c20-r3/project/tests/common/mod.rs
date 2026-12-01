//! Offline Elements execution harness for the offer covenant.
//! Adapted from the bundled fixture: supports multiple explicit inputs/outputs
//! with per-input script/asset/amount and per-output script/asset/amount,
//! a chosen current input index, and optional post-signing output tampering.
#![allow(dead_code)]
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential, hashes::sha256};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{BitMachine, Cmr, bitcoin::secp256k1};
use simplex::simplicityhl::{
    Arguments, TemplateAst, UnstableFeatures, Value, WitnessNameToValueMap, WitnessValues,
};
use std::{collections::HashMap, sync::Arc};

#[derive(Clone, Debug)]
pub struct Input {
    pub script: Vec<u8>,
    /// Asset tag; the asset ID is 32 bytes of this value.
    pub asset: u8,
    pub amount: u64,
}

#[derive(Clone, Debug)]
pub struct Output {
    pub script: Vec<u8>,
    pub asset: u8,
    pub amount: u64,
}

#[derive(Clone, Debug)]
pub struct Tx {
    pub version: u32,
    pub locktime: u32,
    pub sequence: u32,
    /// Current input index for the executing program.
    pub index: u32,
    pub inputs: Vec<Input>,
    pub outputs: Vec<Output>,
    /// If set, the executed transaction changes this output amount after signing.
    pub tamper_output_after_signing: Option<usize>,
}

impl Default for Tx {
    fn default() -> Self {
        Self {
            version: 2,
            locktime: 0,
            sequence: 0xffff_fffe,
            index: 0,
            inputs: Vec::new(),
            outputs: Vec::new(),
            tamper_output_after_signing: None,
        }
    }
}

/// Asset ID bytes for a tag: 32 copies of the tag byte.
pub fn asset_bytes(tag: u8) -> [u8; 32] {
    [tag; 32]
}

/// `0x`-prefixed u256 literal for an asset tag.
pub fn asset_hex(tag: u8) -> String {
    format!("0x{}", hex::encode(asset_bytes(tag)))
}

fn environment(cmr: Cmr, tx: &Tx, outputs: &[Output]) -> ElementsEnv<Arc<elements::Transaction>> {
    let inputs: Vec<elements::TxIn> = tx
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
        .map(|input| ElementsUtxo {
            script_pubkey: elements::Script::from(input.script.clone()),
            asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array(
                asset_bytes(input.asset),
            )),
            value: confidential::Value::Explicit(input.amount),
        })
        .collect();
    let outs: Vec<elements::TxOut> = outputs
        .iter()
        .map(|output| elements::TxOut {
            script_pubkey: elements::Script::from(output.script.clone()),
            asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array(
                asset_bytes(output.asset),
            )),
            value: confidential::Value::Explicit(output.amount),
            ..Default::default()
        })
        .collect();
    let transaction = elements::Transaction {
        version: tx.version,
        lock_time: elements::LockTime::from_consensus(tx.locktime),
        input: inputs,
        output: outs,
    };
    let mut ctrl = vec![0xbe];
    ctrl.extend(
        hex::decode("50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0").unwrap(),
    );
    ElementsEnv::new(
        Arc::new(transaction),
        utxos,
        tx.index,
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

/// SHA256 of a deterministic test key's 32-byte x-only encoding.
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

#[derive(Debug)]
pub struct Failure {
    pub stage: &'static str,
    pub message: String,
}

fn fail(stage: &'static str, message: impl std::fmt::Display) -> Failure {
    Failure {
        stage,
        message: format!("{message}"),
    }
}

/// Instantiate `source` with `params`, satisfy with `witnesses`, and execute
/// against `tx`. Signatures (`@SIGn`) sign the untampered transaction digest.
pub fn run(
    source: &str,
    params: &[(&str, String)],
    witnesses: &[(&str, &str)],
    tx: &Tx,
) -> Result<(), Failure> {
    let template = TemplateAst::new_with_unstable(
        source,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| fail("compilation", e))?;
    let keys = keys();
    let mut arguments = HashMap::new();
    for (name, ty) in template.parameters().iter() {
        let text = params
            .iter()
            .find(|(k, _)| *k == name.as_str())
            .map(|(_, v)| v.clone())
            .ok_or_else(|| fail("arguments", format!("missing argument {name}")))?;
        let value = Value::parse_from_str(&replace(&text, &keys, &[]), ty)
            .map_err(|e| fail("arguments", e))?;
        arguments.insert(name.clone(), value);
    }
    let program = template
        .instantiate(Arguments::from_map(arguments), false)
        .map_err(|e| fail("arguments", e))?;
    let cmr = program.commit().cmr();
    let signing_env = environment(cmr, tx, &tx.outputs);
    let hash = signing_env.c_tx_env().sighash_all().to_byte_array();
    let message = secp256k1::Message::from_digest(hash);
    let secp = secp256k1::Secp256k1::new();
    let signatures: Vec<String> = keys
        .iter()
        .map(|key| format!("0x{}", secp.sign_schnorr_no_aux_rand(&message, key)))
        .collect();
    let mut witness_values = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        if let Some((_, text)) = witnesses.iter().find(|(k, _)| *k == name.as_str()) {
            witness_values.insert(
                name.clone(),
                Value::parse_from_str(&replace(text, &keys, &signatures), ty)
                    .map_err(|e| fail("witness-parsing", e))?,
            );
        }
    }
    let satisfied = program
        .satisfy(WitnessValues::from_map(witness_values))
        .map_err(|e| fail("satisfaction", e))?;
    let mut executed_outputs = tx.outputs.clone();
    if let Some(i) = tx.tamper_output_after_signing {
        executed_outputs[i].amount += 1;
    }
    let env = environment(cmr, tx, &executed_outputs);
    let redeem = satisfied
        .redeem()
        .prune(&env)
        .map_err(|e| fail("execution", e))?;
    let mut machine = BitMachine::for_program(&redeem).map_err(|e| fail("execution", e))?;
    machine
        .exec(&redeem, &env)
        .map_err(|e| fail("execution", e))?;
    Ok(())
}
