//! UNFINISHED DRAFT - does not compile against simplex 0.3.0 / simplicityhl 0.9.0.
//! Not referenced by any test target. The TemplateProgram / Arguments / WitnessValues
//! construction and Program satisfy/execute APIs differ from the bundled fixture and could
//! not be resolved within the session. Kept only as a record of the intended harness.
//!
//! Offline execution harness for the fee-ceiling contract.
//!
//! Adapted from the bundled execution fixture: the transaction model is extended with
//! explicit outputs (including fee outputs) so `total_fee` and `output_hash(0)` see real data.
//! Native digest components (inputs_hash, output_hash(0), ...) are read from the Simplicity
//! jets themselves by running tiny probe programs against the same transaction environment,
//! so the test signs exactly what the contract verifies.
#![allow(dead_code)]
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential, hashes::Hash};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{bitcoin::secp256k1, BitMachine, Cmr};
use simplex::simplicityhl::{Arguments, TemplateProgram, UnstableFeatures, Value, WitnessValues};
use std::{collections::HashMap, sync::Arc};

pub type Env = ElementsEnv<Arc<elements::Transaction>>;

/// Explicit output. An empty script with the fee asset is treated as a fee output by the jets.
#[derive(Clone, Debug)]
pub struct Out {
    pub asset: [u8; 32],
    pub value: u64,
    pub script: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct Tx {
    pub version: u32,
    pub locktime: u32,
    pub sequences: Vec<u32>,
    pub outputs: Vec<Out>,
}

pub const ASSET_NATIVE: [u8; 32] = [0; 32];
pub const ASSET_OTHER: [u8; 32] = [7; 32];
const ASSET_INPUT: [u8; 32] = [1; 32];

/// A regular (non-fee) output with a non-empty script.
pub fn out(asset: [u8; 32], value: u64) -> Out {
    Out { asset, value, script: vec![0x51] }
}

/// A fee output: empty script, explicit asset.
pub fn fee(asset: [u8; 32], value: u64) -> Out {
    Out { asset, value, script: vec![] }
}

/// Test-only key `n` (secret scalar = n). These are NOT the deployment key.
pub fn test_keypair(n: u8) -> secp256k1::Keypair {
    let secp = secp256k1::Secp256k1::new();
    let mut bytes = [0u8; 32];
    bytes[31] = n;
    let secret = secp256k1::SecretKey::from_slice(&bytes).unwrap();
    secp256k1::Keypair::from_secret_key(&secp, &secret)
}

pub fn test_xonly_hex(n: u8) -> String {
    hex::encode(test_keypair(n).x_only_public_key().0.serialize())
}

fn environment(cmr: Cmr, tx: &Tx) -> Env {
    let inputs: Vec<elements::TxIn> = tx
        .sequences
        .iter()
        .map(|s| elements::TxIn {
            sequence: elements::Sequence(*s),
            ..Default::default()
        })
        .collect();
    let utxos: Vec<ElementsUtxo> = tx
        .sequences
        .iter()
        .map(|_| ElementsUtxo {
            script_pubkey: elements::Script::from(vec![0x51, 0x52]),
            asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array(ASSET_INPUT)),
            value: confidential::Value::Explicit(100_000),
        })
        .collect();
    let outputs: Vec<elements::TxOut> = tx
        .outputs
        .iter()
        .map(|o| elements::TxOut {
            asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array(o.asset)),
            value: confidential::Value::Explicit(o.value),
            script_pubkey: elements::Script::from(o.script.clone()),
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
        0,
        cmr,
        elements::taproot::ControlBlock::from_slice(&ctrl).unwrap(),
        None,
        elements::BlockHash::all_zeros(),
    )
}

/// Native value of a jet-only expression, computed by a probe program in `env`.
fn native(env: &Env, expr: &str, ty: &str) -> Result<Value, String> {
    let source = format!("fn main() -> {ty} {{ {expr} }}");
    let template = TemplateProgram::new_with_unstable(
        &source,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| format!("probe compile {expr}: {e}"))?;
    let program = template
        .instantiate(Arguments::from(HashMap::new()), false)
        .map_err(|e| format!("probe instantiate {expr}: {e}"))?;
    let satisfied = program
        .satisfy(WitnessValues::from(HashMap::new()))
        .map_err(|e| format!("probe satisfy {expr}: {e}"))?;
    let redeem = satisfied
        .redeem()
        .prune(env)
        .map_err(|e| format!("probe prune {expr}: {e}"))?;
    let mut machine =
        BitMachine::for_program(&redeem).map_err(|e| format!("probe machine {expr}: {e}"))?;
    let out = machine
        .exec(&redeem, env)
        .map_err(|e| format!("probe exec {expr}: {e}"))?;
    eprintln!("PROBE {expr} => {out:?}");
    Ok(out)
}

/// Contract digest T and signing message exactly as specified:
/// T   = H(BE32(V) || inputs_hash || output_hash(0) || output_scripts_hash || input_utxos_hash)
/// msg = H(G || T || E || BE32(i))
pub fn signing_message(env: &Env) -> Result<[u8; 32], String> {
    let _ = native(env, "jet::version()", "u32")?;
    Err("probe only".into())
}

#[derive(Debug, Clone)]
pub struct Failure {
    pub stage: &'static str,
    pub message: String,
}

/// How the signature witness is produced.
#[derive(Clone, Debug)]
pub enum Sig {
    /// Sign the native contract message with the test key `n`.
    Key(u8),
    /// Raw witness text, e.g. "0x00..." (64 bytes).
    Raw(String),
}

/// Compile `source`, instantiate `KEY` with `key_hex`, sign the message built from
/// `sign_tx`, then execute the spend against `exec_tx`.
pub fn run(source: &str, key_hex: &str, sign_tx: &Tx, exec_tx: &Tx, sig: &Sig) -> Result<(), Failure> {
    let fail = |stage: &'static str, message: String| Failure { stage, message };
    let template = TemplateProgram::new_with_unstable(
        source,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| fail("compilation", e.to_string()))?;
    let mut arguments = HashMap::new();
    for (name, ty) in template.parameters().iter() {
        let text = match name.as_ref() {
            "KEY" => format!("0x{key_hex}"),
            other => return Err(fail("arguments", format!("missing argument {other}"))),
        };
        let value = Value::parse_from_str(&text, ty).map_err(|e| fail("arguments", e.to_string()))?;
        arguments.insert(name.clone(), value);
    }
    let program = template
        .instantiate(Arguments::from(arguments), false)
        .map_err(|e| fail("arguments", e.to_string()))?;
    let cmr = program.commit().cmr();

    let sign_env = environment(cmr, sign_tx);
    let sig_text = match sig {
        Sig::Raw(text) => text.clone(),
        Sig::Key(n) => {
            let msg = signing_message(&sign_env).map_err(|e| fail("probe", e))?;
            let secp = secp256k1::Secp256k1::new();
            let message = secp256k1::Message::from_digest(msg);
            format!("0x{}", secp.sign_schnorr_no_aux_rand(&message, &test_keypair(*n)))
        }
    };

    let mut witnesses = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        if name.as_ref() == "SIG" {
            let value = Value::parse_from_str(&sig_text, ty).map_err(|e| fail("witness-parsing", e.to_string()))?;
            witnesses.insert(name.clone(), value);
        }
    }
    let satisfied = program
        .satisfy(WitnessValues::from(witnesses))
        .map_err(|e| fail("satisfaction", e.to_string()))?;
    let env = environment(cmr, exec_tx);
    let redeem = satisfied
        .redeem()
        .prune(&env)
        .map_err(|e| fail("execution", e.to_string()))?;
    let mut machine = BitMachine::for_program(&redeem).map_err(|e| fail("execution", e.to_string()))?;
    machine
        .exec(&redeem, &env)
        .map_err(|e| fail("execution", e.to_string()))?;
    Ok(())
}
