//! Offline execution harness for Simplicity programs in this project.
//!
//! Adapted from the bundled fixture. It signs the transaction's `sig_all_hash`
//! (`@SH1` = key 1 / A, `@SH2` = key 2 / B). It does NOT produce signatures over the
//! custom message in `simf/contract.simf`: the native component jets are not exposed
//! to Rust and cannot be returned from a `fn main()` program (which must produce unit).
#![allow(dead_code)]
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{bitcoin::secp256k1, BitMachine, Cmr};
use simplex::simplicityhl::{
    Arguments, TemplateAst, UnstableFeatures, Value, WitnessNameToValueMap, WitnessValues,
};
use std::{collections::HashMap, sync::Arc};

/// Transaction fields controlled by the test.
#[derive(Clone, Copy, Debug)]
pub struct Tx {
    pub locktime: u32,
    pub sequence: u32,
    pub version: u32,
    /// Adds a second ordinary (final-sequence) input.
    pub extra_input: bool,
    /// Changes the output value (applied to the execution environment only).
    pub mutate_output: bool,
}

impl Default for Tx {
    fn default() -> Self {
        Self {
            locktime: 0,
            sequence: 0xffff_fffe,
            version: 2,
            extra_input: false,
            mutate_output: false,
        }
    }
}

#[derive(Debug)]
pub struct Failure {
    pub stage: &'static str,
    pub message: String,
}

fn fail(stage: &'static str, message: impl ToString) -> Failure {
    Failure {
        stage,
        message: message.to_string(),
    }
}

/// Deterministic test keys: index 1 is secret 1 (x-only = fixed key A), 2 is B, 3 is C.
pub fn keys() -> Vec<secp256k1::Keypair> {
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

fn environment(cmr: Cmr, tx: &Tx, mutate: bool) -> ElementsEnv<Arc<elements::Transaction>> {
    let mut inputs = vec![elements::TxIn {
        sequence: elements::Sequence(tx.sequence),
        ..Default::default()
    }];
    if tx.extra_input {
        inputs.push(elements::TxIn {
            sequence: elements::Sequence(0xffff_ffff),
            ..Default::default()
        });
    }
    let utxos = inputs
        .iter()
        .map(|_| ElementsUtxo {
            script_pubkey: elements::Script::new(),
            asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array([1; 32])),
            value: confidential::Value::Explicit(100_000),
        })
        .collect();
    let transaction = elements::Transaction {
        version: tx.version,
        lock_time: elements::LockTime::from_consensus(tx.locktime),
        input: inputs,
        output: vec![elements::TxOut {
            asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array([1; 32])),
            value: confidential::Value::Explicit(if mutate { 99_998 } else { 99_999 }),
            ..Default::default()
        }],
    };
    let mut ctrl = vec![0xbe];
    ctrl.extend(
        hex::decode("50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0").unwrap(),
    );
    ElementsEnv::new(
        Arc::new(transaction),
        utxos,
        0,
        cmr,
        elements::taproot::ControlBlock::from_slice(&ctrl).unwrap(),
        None,
        elements::BlockHash::from_byte_array([0; 32]),
    )
}

/// Compiles `source` (no parameters), signs for `sign_tx`, executes against `exec_tx`.
///
/// Witness tokens: `@SH1` / `@SH2` = BIP340 signature over `sig_all_hash` by key 1 / key 2;
/// `@INVALID` = 64 zero bytes.
pub fn evaluate(
    source: &str,
    sign_tx: Tx,
    exec_tx: Tx,
    witnesses: &[(&str, &str)],
) -> Result<(), Failure> {
    let template = TemplateAst::new_with_unstable(
        source,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| fail("compilation", e))?;
    let program = template
        .instantiate(Arguments::from_map(HashMap::new()), false)
        .map_err(|e| fail("arguments", e))?;
    let cmr = program.commit().cmr();
    let keys = keys();
    let sign_env = environment(cmr, &sign_tx, false);
    let sighash = sign_env.c_tx_env().sighash_all().to_byte_array();
    let secp = secp256k1::Secp256k1::new();
    let sign = |key: &secp256k1::Keypair| {
        let message = secp256k1::Message::from_digest(sighash);
        format!("0x{}", secp.sign_schnorr_no_aux_rand(&message, key))
    };
    let replace = |text: &str| {
        text.replace("@SH1", &sign(&keys[0]))
            .replace("@SH2", &sign(&keys[1]))
            .replace("@INVALID", &format!("0x{}", "00".repeat(64)))
    };

    let supplied: HashMap<String, String> = witnesses
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let mut witness_map = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        if let Some(text) = supplied.get(name.as_str()) {
            let value = Value::parse_from_str(&replace(text), ty)
                .map_err(|e| fail("witness-parsing", e))?;
            witness_map.insert(name.clone(), value);
        }
    }
    let satisfied = program
        .satisfy(WitnessValues::from_map(witness_map))
        .map_err(|e| fail("satisfaction", e))?;
    let env = environment(cmr, &exec_tx, exec_tx.mutate_output);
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
