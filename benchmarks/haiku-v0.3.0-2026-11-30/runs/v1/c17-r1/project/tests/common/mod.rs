//! Offline execution harness for the input-only authorization policy.
//!
//! Adapted from the bundled fixture (`contract_test_fixture.rs`). The policy signs a custom
//! digest, not `sig_all_hash`, so this harness adds: (1) a message helper that executes a
//! SimplicityHL expression in the same transaction environment and extracts its 32-byte output,
//! (2) signatures by the deterministic test keys over that digest (`@SIG{i}`), (3) signatures
//! over `sig_all_hash` (`@SIGALL{i}`) for negative tests, and (4) a per-case input index.
//! Signing transaction and executing transaction are separate so tests can alter one field.
#![allow(dead_code)]
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{bitcoin::secp256k1, BitMachine, Cmr};
use simplex::simplicityhl::{
    Arguments, TemplateAst, UnstableFeatures, Value, WitnessNameToValueMap, WitnessValues,
};
use std::{collections::HashMap, sync::Arc};

type Env = ElementsEnv<Arc<elements::Transaction>>;

#[derive(Clone, Copy, Debug)]
pub struct Tx {
    pub locktime: u32,
    pub sequence: u32,
    pub version: u32,
    pub other_sequence: Option<u32>,
    pub mutate_output_after_signing: bool,
    pub index: u32,
}

impl Default for Tx {
    fn default() -> Self {
        Self {
            locktime: 0,
            sequence: 0xffff_fffe,
            version: 2,
            other_sequence: None,
            mutate_output_after_signing: false,
            index: 0,
        }
    }
}

#[derive(Debug)]
pub struct Failure {
    pub stage: &'static str,
    pub message: String,
}

fn environment(cmr: Cmr, tx: &Tx) -> Env {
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
            value: confidential::Value::Explicit(if tx.mutate_output_after_signing {
                99_998
            } else {
                99_999
            }),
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
        tx.index,
        cmr,
        elements::taproot::ControlBlock::from_slice(&ctrl).unwrap(),
        None,
        elements::BlockHash::from_byte_array([0; 32]),
    )
}

/// Deterministic test keys: secret n (1..=8). Key 1 is the fixed key A (x-only generator point).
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

/// Runs `message_program` (a `fn main() -> u256`) in `env` and returns its 32-byte output.
fn custom_message(message_program: &str, env: &Env) -> Result<[u8; 32], String> {
    let template = TemplateAst::new_with_unstable(
        message_program,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| format!("message helper compilation: {e}"))?;
    let program = template
        .instantiate(Arguments::from_map(HashMap::new()), false)
        .map_err(|e| format!("message helper arguments: {e}"))?;
    let satisfied = program
        .satisfy(WitnessValues::from_map(HashMap::new()))
        .map_err(|e| format!("message helper satisfaction: {e}"))?;
    let redeem = satisfied
        .redeem()
        .prune(env)
        .map_err(|e| format!("message helper execution: {e}"))?;
    let mut machine =
        BitMachine::for_program(&redeem).map_err(|e| format!("message helper: {e}"))?;
    let output = machine
        .exec(&redeem, env)
        .map_err(|e| format!("message helper execution: {e}"))?;
    let text = output.to_string();
    let bytes = hex::decode(text.trim_start_matches("0x"))
        .map_err(|e| format!("message helper output decode ({text}): {e}"))?;
    bytes
        .try_into()
        .map_err(|_| format!("message helper output is not 32 bytes: {text}"))
}

fn replace(text: &str, keys: &[secp256k1::Keypair], custom: &[String], sighash: &[String]) -> String {
    let mut text = text.to_string();
    for (i, key) in keys.iter().enumerate() {
        text = text.replace(
            &format!("@PK{}", i + 1),
            &format!("0x{}", key.x_only_public_key().0),
        );
        if let Some(sig) = sighash.get(i) {
            text = text.replace(&format!("@SIGALL{}", i + 1), sig);
        }
        if let Some(sig) = custom.get(i) {
            text = text.replace(&format!("@SIG{}", i + 1), sig);
        }
    }
    text.replace("@INVALID", &format!("0x{}", "00".repeat(64)))
}

/// Instantiates `source` (no parameters), signs `message_program`'s digest computed in the
/// `signed` transaction environment, and executes the satisfied program in the `tx` environment.
///
/// Witness placeholders: `@SIG{i}` (custom digest by key i), `@SIGALL{i}` (sig_all_hash by key i),
/// `@PK{i}` (x-only key i), `@INVALID` (64 zero bytes).
pub fn evaluate(
    source: &str,
    message_program: Option<&str>,
    witnesses: &[(&str, &str)],
    signed: Tx,
    tx: Tx,
) -> Result<(), Failure> {
    let fail = |stage: &'static str, message: String| Failure { stage, message };
    let template = TemplateAst::new_with_unstable(
        source,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| fail("compilation", e.to_string()))?;
    let program = template
        .instantiate(Arguments::from_map(HashMap::new()), false)
        .map_err(|e| fail("arguments", e.to_string()))?;
    let cmr = program.commit().cmr();

    let signed = Tx {
        mutate_output_after_signing: false,
        ..signed
    };
    let signing_env = environment(cmr, &signed);
    let sighash_msg =
        secp256k1::Message::from_digest(signing_env.c_tx_env().sighash_all().to_byte_array());

    let keys = keys();
    let secp = secp256k1::Secp256k1::new();
    // Custom-digest signatures exist only when a message program is supplied.
    let custom: Vec<String> = match message_program {
        Some(program) => {
            let digest =
                custom_message(program, &signing_env).map_err(|m| fail("message", m))?;
            let custom_msg = secp256k1::Message::from_digest(digest);
            keys.iter()
                .map(|k| format!("0x{}", secp.sign_schnorr_no_aux_rand(&custom_msg, k)))
                .collect()
        }
        None => Vec::new(),
    };
    let sighash: Vec<String> = keys
        .iter()
        .map(|k| format!("0x{}", secp.sign_schnorr_no_aux_rand(&sighash_msg, k)))
        .collect();

    let supplied: HashMap<&str, &str> = witnesses.iter().copied().collect();
    let mut witness_map = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        if let Some(text) = supplied.get(name.as_str()) {
            if custom.is_empty() && (1..=8).any(|i| text.contains(&format!("@SIG{i}"))) {
                return Err(fail(
                    "harness",
                    "@SIGn placeholder requires a message program".to_string(),
                ));
            }
            let value = Value::parse_from_str(&replace(text, &keys, &custom, &sighash), ty)
                .map_err(|e| fail("witness-parsing", e.to_string()))?;
            witness_map.insert(name.clone(), value);
        }
    }
    let satisfied = program
        .satisfy(WitnessValues::from_map(witness_map))
        .map_err(|e| fail("satisfaction", e.to_string()))?;

    let env = environment(cmr, &tx);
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
