//! Offline covenant execution harness (adapted from the bundled fixture).
//! Builds a Liquid transaction environment with explicit or confidential
//! input/output positions, instantiates the contract, satisfies the BRANCH
//! witness and executes the redeem node with the native BitMachine.
#![allow(dead_code)]
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{
    self, confidential, taproot::ControlBlock, AssetId, AssetIssuance, BlockHash, LockTime, Script,
    Transaction, TxIn, TxOut,
};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{BitMachine, Cmr};
use simplex::simplicityhl::{Arguments, TemplateProgram, UnstableFeatures, Value, WitnessValues};
use std::{collections::HashMap, sync::Arc};

const CTRL_HASH: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

/// Deployment parameters (fixed at instantiation).
pub fn params() -> Vec<(&'static str, String)> {
    vec![
        ("START_TIME", "100".to_string()),
        ("EXPIRY_TIME", "200".to_string()),
        ("COLLATERAL_ASSET_ID", hx(&[0x11; 32])),
        ("SETTLEMENT_ASSET_ID", hx(&[0x22; 32])),
        ("OPTION_ASSET_ID", hx(&[0x33; 32])),
        ("GRANTOR_ASSET_ID", hx(&[0x44; 32])),
        ("OPTION_REISSUANCE_TOKEN_ID", hx(&[0x55; 32])),
        ("GRANTOR_REISSUANCE_TOKEN_ID", hx(&[0x66; 32])),
        ("COLLATERAL_PER_CONTRACT", "1000".to_string()),
        ("SETTLEMENT_PER_CONTRACT", "500".to_string()),
    ]
}

pub fn hx(bytes: &[u8]) -> String {
    let body: String = bytes.iter().map(|b| format!("{:02x}", b)).collect();
    format!("0x{body}")
}

/// A 32-byte scalar whose value is `n` (big-endian), used as a blinding factor.
pub fn scalar(n: u8) -> [u8; 32] {
    let mut b = [0u8; 32];
    b[31] = n;
    b
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

#[derive(Clone, Debug)]
pub enum Pos {
    /// explicit asset tag byte (repeated to 32 bytes) and amount
    Explicit { asset: u8, amount: u64 },
    /// confidential asset and value commitments with blinding factors
    Conf { asset: u8, abf: [u8; 32], vbf: [u8; 32], amount: u64 },
}

#[derive(Clone, Debug)]
pub struct Io {
    pub script: Vec<u8>,
    pub pos: Pos,
}

#[derive(Clone, Debug)]
pub struct In {
    pub io: Io,
    /// explicit issuance asset amount, if this input issues
    pub issuance: Option<u64>,
    pub sequence: u32,
}

#[derive(Clone, Debug)]
pub struct Spec {
    pub inputs: Vec<In>,
    pub outputs: Vec<Io>,
    pub lock_time: u32,
    pub index: u32,
}

type Secp = elements::secp256k1_zkp::Secp256k1<elements::secp256k1_zkp::All>;

fn asset_value(pos: &Pos, secp: &Secp) -> (confidential::Asset, confidential::Value) {
    match pos {
        Pos::Explicit { asset, amount } => (
            confidential::Asset::Explicit(AssetId::from_byte_array([*asset; 32])),
            confidential::Value::Explicit(*amount),
        ),
        Pos::Conf { asset, abf, vbf, amount } => {
            let id = AssetId::from_byte_array([*asset; 32]);
            let abf = elements::confidential::AssetBlindingFactor::from_slice(abf).unwrap();
            let asset_commit = confidential::Asset::new_confidential(secp, id, abf);
            let generator = match asset_commit {
                confidential::Asset::Confidential(g) => g,
                _ => unreachable!(),
            };
            let blind = elements::secp256k1_zkp::Tweak::from_slice(vbf).unwrap();
            let value_commit = elements::secp256k1_zkp::PedersenCommitment::new(secp, *amount, blind, generator);
            (asset_commit, confidential::Value::Confidential(value_commit))
        }
    }
}

fn issuance(amount: Option<u64>) -> AssetIssuance {
    match amount {
        None => AssetIssuance::default(),
        Some(a) => AssetIssuance {
            amount: confidential::Value::Explicit(a),
            ..Default::default()
        },
    }
}

fn build_env(cmr: Cmr, spec: &Spec) -> ElementsEnv<Arc<Transaction>> {
    let secp = elements::secp256k1_zkp::Secp256k1::new();
    let input: Vec<TxIn> = spec
        .inputs
        .iter()
        .map(|i| TxIn {
            sequence: elements::Sequence(i.sequence),
            asset_issuance: issuance(i.issuance),
            ..Default::default()
        })
        .collect();
    let utxos: Vec<ElementsUtxo> = spec
        .inputs
        .iter()
        .map(|i| {
            let (asset, value) = asset_value(&i.io.pos, &secp);
            ElementsUtxo {
                script_pubkey: Script::from(i.io.script.clone()),
                asset,
                value,
            }
        })
        .collect();
    let output: Vec<TxOut> = spec
        .outputs
        .iter()
        .map(|o| {
            let (asset, value) = asset_value(&o.pos, &secp);
            TxOut {
                asset,
                value,
                script_pubkey: Script::from(o.script.clone()),
                ..Default::default()
            }
        })
        .collect();
    let tx = Transaction {
        version: 2,
        lock_time: LockTime::from_consensus(spec.lock_time),
        input,
        output,
    };
    let mut ctrl = vec![0xbe];
    ctrl.extend(unhex(CTRL_HASH));
    ElementsEnv::new(
        Arc::new(tx),
        utxos,
        spec.index,
        cmr,
        ControlBlock::from_slice(&ctrl).unwrap(),
        None,
        BlockHash::from_byte_array([0; 32]),
    )
}

/// Ok on acceptance. Err carries "stage: message".
pub fn evaluate(source: &str, spec: &Spec, branch: &str) -> Result<(), String> {
    let template = TemplateProgram::from(source);
    let supplied = params();
    let mut arguments = HashMap::new();
    for (name, ty) in template.parameters().iter() {
        let text = supplied
            .iter()
            .find(|(n, _)| *n == name.as_ref())
            .map(|(_, v)| v.clone())
            .ok_or_else(|| format!("arguments: missing {name}"))?;
        let value = Value::parse_from_str(&text, ty).map_err(|e| format!("arguments: {e}"))?;
        arguments.insert(name.clone(), value);
    }
    let program = template
        .instantiate(Arguments::from(arguments), false)
        .map_err(|e| format!("arguments: {e}"))?;
    let cmr = program.commit().cmr();
    let mut witnesses = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        let value = Value::parse_from_str(branch, ty).map_err(|e| format!("witness-parsing: {e}"))?;
        witnesses.insert(name.clone(), value);
    }
    let satisfied = program
        .satisfy(WitnessValues::from(witnesses))
        .map_err(|e| format!("satisfaction: {e}"))?;
    let env = build_env(cmr, spec);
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
