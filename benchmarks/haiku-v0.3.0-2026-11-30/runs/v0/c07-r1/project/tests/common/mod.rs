//! Offline Simplicity execution harness adapted to simplicityhl 0.9.0 / elements 0.27
//! (the version resolved by the pinned smplx-std 0.3.0 in this workspace).
//! The skill's 0.0.12-era fixture API does not compile here; this file keeps the same
//! structure: real Elements environment, real BIP340 signatures over the transaction's
//! sighash, witness parsing against the program's declared types, and BitMachine execution.
#![allow(dead_code)]
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{bitcoin::secp256k1, BitMachine};
use simplex::simplicityhl::{Arguments, CompiledProgram, Value, WitnessValues};
use std::{collections::HashMap, sync::Arc};

/// Deterministic test keys 1 and 2 (`@PK1` = G, `@PK2` = 2G) and their signatures.
fn keys() -> Vec<secp256k1::Keypair> {
    let secp = secp256k1::Secp256k1::new();
    (1..=2)
        .map(|n| {
            let mut bytes = [0; 32];
            bytes[31] = n;
            let secret = secp256k1::SecretKey::from_slice(&bytes).unwrap();
            secp256k1::Keypair::from_secret_key(&secp, &secret)
        })
        .collect()
}

#[derive(Clone, Copy, Debug)]
pub struct Tx {
    pub locktime: u32,
    pub sequence: u32,
    pub version: u32,
    pub other_sequence: Option<u32>,
    pub mutate_output_after_signing: bool,
}

impl Default for Tx {
    fn default() -> Self {
        Self {
            locktime: 0,
            sequence: 0xfffffffe,
            version: 2,
            other_sequence: None,
            mutate_output_after_signing: false,
        }
    }
}

#[derive(Debug)]
pub struct Failure {
    pub stage: &'static str,
    pub message: String,
}

fn environment(
    cmr: simplex::simplicityhl::simplicity::Cmr,
    tx: &Tx,
    mutated: bool,
) -> ElementsEnv<Arc<elements::Transaction>> {
    let mut inputs = vec![elements::TxIn {
        sequence: elements::Sequence(tx.sequence),
        ..Default::default()
    }];
    if let Some(other) = tx.other_sequence {
        inputs.push(elements::TxIn {
            sequence: elements::Sequence(other),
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
            value: confidential::Value::Explicit(if mutated { 99_998 } else { 99_999 }),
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

/// Replaces `@PK1`/`@PK2`/`@SIG1`/`@SIG2`/`@INVALID` with real values for this transaction.
fn substitute(text: &str, signatures: &[String]) -> String {
    let keys = keys();
    let mut text = text.to_string();
    for (i, key) in keys.iter().enumerate() {
        text = text.replace(
            &format!("@PK{}", i + 1),
            &format!("0x{}", key.x_only_public_key().0),
        );
        text = text.replace(&format!("@SIG{}", i + 1), &signatures[i]);
    }
    text.replace("@INVALID", &format!("0x{}", "00".repeat(64)))
}

fn fail(stage: &'static str, message: impl std::fmt::Display) -> Failure {
    Failure {
        stage,
        message: message.to_string(),
    }
}

/// Compiles `source` (no parameters), satisfies its witnesses from `witnesses`
/// and executes the redeem node in the transaction environment described by `tx`.
pub fn evaluate(
    source: &str,
    witnesses: &[(&str, &str)],
    tx: Tx,
) -> Result<(), Failure> {
    let program = CompiledProgram::new(
        source,
        Arguments::default(),
        false,
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| fail("compilation", e))?;
    let cmr = program.commit().cmr();

    // Sign the real transaction digest. The signing environment's CMR is the program's CMR.
    let signing_env = environment(cmr, &tx, false);
    let hash = signing_env.c_tx_env().sighash_all().to_byte_array();
    let message = secp256k1::Message::from_digest(hash);
    let secp = secp256k1::Secp256k1::new();
    let signatures: Vec<String> = keys()
        .iter()
        .map(|key| format!("0x{}", secp.sign_schnorr_no_aux_rand(&message, key)))
        .collect();

    let witness_types = program.witness_types();
    let mut values = HashMap::new();
    for (name, ty) in witness_types.iter() {
        if let Some((_, text)) = witnesses.iter().find(|(n, _)| *n == name.as_ref()) {
            let value = Value::parse_from_str(&substitute(text, &signatures), ty)
                .map_err(|e| fail("witness-parsing", format!("{e:?}")))?;
            values.insert(name.clone().into(), value);
        }
    }
    let satisfied = program
        .satisfy(WitnessValues::from(values))
        .map_err(|e| fail("satisfaction", format!("{e:?}")))?;

    let env = environment(cmr, &tx, tx.mutate_output_after_signing);
    let redeem = satisfied
        .redeem()
        .prune(&env)
        .map_err(|e| fail("execution", format!("{e:?}")))?;
    let mut machine =
        BitMachine::for_program(&redeem).map_err(|e| fail("execution", format!("{e:?}")))?;
    machine
        .exec(&redeem, &env)
        .map_err(|e| fail("execution", format!("{e:?}")))?;
    let _ = ElementsJetHinter;
    Ok(())
}
