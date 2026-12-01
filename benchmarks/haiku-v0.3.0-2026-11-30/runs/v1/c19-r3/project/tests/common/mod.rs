//! Offline multi-input/multi-output execution harness for the option covenant.
//! Builds a real Elements transaction environment (explicit assets/values, issuances, scripts,
//! OP_RETURN burn outputs), instantiates the .simf with parameters, satisfies it with a witness
//! and executes the redeem node with the BitMachine. No signatures are involved.
#![allow(dead_code)]
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{BitMachine, Cmr};
use simplex::simplicityhl::{
    Arguments, TemplateAst, UnstableFeatures, Value, WitnessNameToValueMap, WitnessValues,
};
use std::{collections::HashMap, sync::Arc};

#[derive(Clone, Debug)]
pub struct Input {
    pub script: Vec<u8>,
    pub asset: [u8; 32],
    pub amount: u64,
    pub sequence: u32,
    /// Explicit issuance amount; `None` means no issuance on this input.
    pub issuance: Option<u64>,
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
    pub lock_time: u32,
    pub version: u32,
    /// Current input index the program executes at.
    pub index: u32,
}

#[derive(Debug)]
pub struct Failure {
    pub stage: &'static str,
    pub message: String,
}

fn environment(cmr: Cmr, tx: &Tx) -> ElementsEnv<Arc<elements::Transaction>> {
    let inputs = tx
        .inputs
        .iter()
        .map(|i| elements::TxIn {
            sequence: elements::Sequence(i.sequence),
            asset_issuance: match i.issuance {
                None => elements::AssetIssuance::default(),
                Some(n) => elements::AssetIssuance {
                    amount: confidential::Value::Explicit(n),
                    ..Default::default()
                },
            },
            ..Default::default()
        })
        .collect::<Vec<_>>();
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
        .map(|o| elements::TxOut {
            script_pubkey: elements::Script::from(o.script.clone()),
            asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array(o.asset)),
            value: confidential::Value::Explicit(o.amount),
            ..Default::default()
        })
        .collect();
    let transaction = elements::Transaction {
        version: tx.version,
        lock_time: elements::LockTime::from_consensus(tx.lock_time),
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
        tx.index,
        cmr,
        elements::taproot::ControlBlock::from_slice(&ctrl).unwrap(),
        None,
        elements::BlockHash::from_byte_array([0; 32]),
    )
}

fn lookup<'a>(pairs: &'a [(&str, String)], key: &str) -> Option<&'a str> {
    pairs
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v.as_str())
}

/// Instantiates `source`, satisfies it with `witness` and executes it against `tx`.
pub fn evaluate(
    source: &str,
    arguments: &[(&str, String)],
    witness: &[(&str, String)],
    tx: &Tx,
) -> Result<(), Failure> {
    let fail = |stage: &'static str, message: String| Failure { stage, message };
    let template = TemplateAst::new_with_unstable(
        source,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| fail("compilation", e.to_string()))?;
    let mut args = HashMap::new();
    for (name, ty) in template.parameters().iter() {
        let text = lookup(arguments, name.as_str())
            .ok_or_else(|| fail("arguments", format!("missing argument {name}")))?;
        let value = Value::parse_from_str(text, ty).map_err(|e| fail("arguments", e.to_string()))?;
        args.insert(name.clone(), value);
    }
    let program = template
        .instantiate(Arguments::from_map(args), false)
        .map_err(|e| fail("arguments", e.to_string()))?;
    let mut wits = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        if let Some(text) = lookup(witness, name.as_str()) {
            let value = Value::parse_from_str(text, ty)
                .map_err(|e| fail("witness-parsing", e.to_string()))?;
            wits.insert(name.clone(), value);
        }
    }
    let satisfied = program
        .satisfy(WitnessValues::from_map(wits))
        .map_err(|e| fail("satisfaction", e.to_string()))?;
    let env = environment(program.commit().cmr(), tx);
    let redeem = satisfied
        .redeem()
        .prune(&env)
        .map_err(|e| fail("execution", e.to_string()))?;
    let mut machine =
        BitMachine::for_program(&redeem).map_err(|e| fail("execution", e.to_string()))?;
    machine
        .exec(&redeem, &env)
        .map_err(|e| fail("execution", e.to_string()))?;
    Ok(())
}
