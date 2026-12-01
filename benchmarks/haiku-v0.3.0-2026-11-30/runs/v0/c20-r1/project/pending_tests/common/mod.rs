//! Offline execution harness for the offer covenant.
//!
//! Adapted from the bundled execution fixture: the transaction environment is
//! generalized to N explicit inputs and M explicit outputs (asset, amount, script),
//! a configurable current input index, and configurable lock time / version.
//! Keys, signatures and witness parsing follow the fixture's conventions:
//! `@PK1..@PK8` are x-only keys, `@SIG1..@SIG8` are BIP340 signatures over the
//! transaction's `sighash_all`, and `@INVALID` is a zeroed 64-byte signature.
#![allow(dead_code)]
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential, hashes::Hash};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{bitcoin::secp256k1, BitMachine, Cmr};
use simplex::simplicityhl::{Arguments, TemplateProgram, UnstableFeatures, Value, WitnessValues};
use std::{collections::HashMap, sync::Arc};

#[derive(Clone, Debug)]
pub struct Input {
    pub script: Vec<u8>,
    pub asset: [u8; 32],
    pub amount: u64,
    pub sequence: u32,
}

#[derive(Clone, Debug)]
pub struct Output {
    pub script: Vec<u8>,
    pub asset: [u8; 32],
    pub amount: u64,
}

#[derive(Clone, Debug)]
pub struct Tx {
    pub inputs: Vec<Input>,
    pub outputs: Vec<Output>,
    /// Current input index (the input being executed).
    pub index: usize,
    pub locktime: u32,
    pub version: u32,
    /// Signs first, then changes output 0's amount, so signatures must fail.
    pub mutate_output_after_signing: bool,
}

impl Tx {
    pub fn new(inputs: Vec<Input>, outputs: Vec<Output>) -> Self {
        Self {
            inputs,
            outputs,
            index: 0,
            locktime: 0,
            version: 2,
            mutate_output_after_signing: false,
        }
    }
}

/// Input with a non-final sequence (0xfffffffe). Script and asset are 1-byte tags
/// expanded to 32-byte asset IDs / script bytes.
pub fn inp(script: u8, asset: u8, amount: u64) -> Input {
    Input {
        script: vec![script],
        asset: [asset; 32],
        amount,
        sequence: 0xffff_fffe,
    }
}

pub fn out(script: u8, asset: u8, amount: u64) -> Output {
    Output {
        script: vec![script],
        asset: [asset; 32],
        amount,
    }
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
        .map(|(n, o)| elements::TxOut {
            script_pubkey: elements::Script::from(o.script.clone()),
            asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array(o.asset)),
            value: confidential::Value::Explicit(if mutated && n == 0 {
                o.amount - 1
            } else {
                o.amount
            }),
            ..Default::default()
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
        tx.index as u32,
        cmr,
        elements::taproot::ControlBlock::from_slice(&ctrl).unwrap(),
        None,
        elements::BlockHash::all_zeros(),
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

/// SHA256 of fixture key `index`'s 32-byte x-only encoding.
pub fn pubkey_hash(index: usize) -> String {
    assert!((1..=8).contains(&index), "fixture key index must be 1 through 8");
    let key = keys()[index - 1].x_only_public_key().0.serialize();
    format!("0x{}", elements::hashes::sha256::Hash::hash(&key))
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

/// Arguments/witnesses are (name, text) pairs; text uses SimplicityHL literal syntax.
pub type Pairs = Vec<(&'static str, String)>;

fn evaluate_inner(
    template: &TemplateProgram,
    args: &Pairs,
    wit: &Pairs,
    tx: &Tx,
) -> Result<(), String> {
    let keys = keys();
    let mut arguments = HashMap::new();
    for (name, ty) in template.parameters().iter() {
        let text = args
            .iter()
            .find(|(k, _)| *k == name.as_ref())
            .map(|(_, v)| v.as_str())
            .ok_or_else(|| format!("arguments: missing argument {name}"))?;
        let value = Value::parse_from_str(&replace(text, &keys, &[]), ty)
            .map_err(|e| format!("arguments: {e}"))?;
        arguments.insert(name.clone(), value);
    }
    let program = template
        .instantiate(Arguments::from(arguments), false)
        .map_err(|e| format!("arguments: {e}"))?;
    let signing_env = environment(program.commit().cmr(), tx, false);
    let hash = signing_env.c_tx_env().sighash_all().to_byte_array();
    let message = secp256k1::Message::from_digest(hash);
    let secp = secp256k1::Secp256k1::new();
    let signatures: Vec<_> = keys
        .iter()
        .map(|key| format!("0x{}", secp.sign_schnorr_no_aux_rand(&message, key)))
        .collect();
    let mut witnesses = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        if let Some((_, text)) = wit.iter().find(|(k, _)| *k == name.as_ref()) {
            witnesses.insert(
                name.clone(),
                Value::parse_from_str(&replace(text, &keys, &signatures), ty)
                    .map_err(|e| format!("witness-parsing: {e}"))?,
            );
        }
    }
    let satisfied = program
        .satisfy(WitnessValues::from(witnesses))
        .map_err(|e| format!("satisfaction: {e}"))?;
    let env = environment(program.commit().cmr(), tx, tx.mutate_output_after_signing);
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

/// Compiles `source`, instantiates it with `args`, satisfies it with `wit`, and
/// executes it against `tx`. `Ok(())` means the predicate accepted the spend.
pub fn evaluate(source: &str, args: &Pairs, wit: &Pairs, tx: &Tx) -> Result<(), Failure> {
    let template = TemplateProgram::new_with_unstable(
        source,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| Failure {
        stage: "compilation",
        message: e.to_string(),
    })?;
    evaluate_inner(&template, args, wit, tx).map_err(|message| {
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
