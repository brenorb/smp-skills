//! Offline execution harness for the lending predicate. Adapted from the bundled
//! single-input fixture: it builds a multi-input, multi-output Elements environment
//! so covenant output/state checks can be executed. Contains no policy expectations.
#![allow(dead_code)]
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential, hashes::sha256};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{bitcoin::secp256k1, BitMachine};
use simplex::simplicityhl::{
    Arguments, TemplateAst, UnstableFeatures, Value, WitnessNameToValueMap, WitnessValues,
};
use std::{collections::HashMap, sync::Arc};

pub const SOURCE: &str = include_str!("../../simf/contract.simf");
const INTERNAL_HEX: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

// Asset identifiers (each asset is [id; 32]).
pub const CA: u8 = 0xc0;
pub const PA: u8 = 0xa0;
pub const BN: u8 = 0xb0;
pub const LN: u8 = 0x10;

// Deployment parameters used by every test.
pub const C: u64 = 2000;
pub const P: u64 = 1000;
pub const R: u64 = 1000;
pub const E: u32 = 500;

// Vault/principal scripts; the deployment hashes are SHA256 of these bytes.
pub const PH_S: &[u8] = &[0x51, 0x01, 0xa0];
pub const LA_S: &[u8] = &[0x52, 0x01, 0x0a];
pub const LF_S: &[u8] = &[0x52, 0x01, 0x0f];
pub const FA_S: &[u8] = &[0x53, 0x01, 0x0a];
pub const FF_S: &[u8] = &[0x53, 0x01, 0x0f];
// Unconstrained script (OP_TRUE) and a null-data (burn) script.
pub const ANY: &[u8] = &[0x51];
pub const NULL: &[u8] = &[0x6a, 0x01, 0x42];

const TAPDATA_TAG: &str = "TapData";

#[derive(Clone)]
pub enum Spk {
    /// Script S(a, d) computed from the executing leaf, with state (a, d).
    State(bool, u64),
    Raw(&'static [u8]),
    Null,
}

#[derive(Clone)]
pub struct Io {
    pub asset: u8,
    pub amount: u64,
    pub spk: Spk,
}

pub fn io(asset: u8, amount: u64, spk: Spk) -> Io {
    Io { asset, amount, spk }
}

pub struct Case {
    pub inputs: Vec<Io>,
    pub outputs: Vec<Io>,
    pub current: u32,
    pub lock_time: u32,
    pub witness: &'static str,
}

pub fn case(inputs: Vec<Io>, outputs: Vec<Io>, current: u32, witness: &'static str) -> Case {
    Case { inputs, outputs, current, lock_time: 0, witness }
}

fn sha(bytes: &[u8]) -> [u8; 32] {
    sha256::Hash::hash(bytes).to_byte_array()
}

// BIP340-style tagged hash: SHA256(SHA256(tag) || SHA256(tag) || parts...).
fn tagged(tag: &str, parts: &[&[u8]]) -> [u8; 32] {
    let t = sha(tag.as_bytes());
    let mut buf = Vec::new();
    buf.extend_from_slice(&t);
    buf.extend_from_slice(&t);
    for p in parts {
        buf.extend_from_slice(p);
    }
    sha(&buf)
}

fn hex(bytes: &[u8]) -> String {
    let mut s = String::from("0x");
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn hex_decode(s: &str) -> Vec<u8> {
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

fn tapdata_leaf(v: u64) -> [u8; 32] {
    let mut be = [0u8; 32];
    be[24..].copy_from_slice(&v.to_be_bytes());
    tagged(TAPDATA_TAG, &[&be])
}

fn branch(a: [u8; 32], b: [u8; 32]) -> [u8; 32] {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    tagged("TapBranch/elements", &[&lo, &hi])
}

/// S(a, d) = SHA256(0x5120 || tweaked_x), with the root built from the executing leaf.
fn state_spk(cmr: &[u8], a: bool, d: u64) -> Vec<u8> {
    let leaf_cmr = tagged("TapLeaf/elements", &[&[0xbe], &[0x20], cmr]);
    let leaf_a = tapdata_leaf(if a { 1 } else { 0 });
    let root = branch(branch(leaf_cmr, leaf_a), tapdata_leaf(d));
    let internal = hex_decode(INTERNAL_HEX);
    let tweak = tagged("TapTweak/elements", &[&internal, &root]);
    let secp = secp256k1::Secp256k1::new();
    let key = secp256k1::XOnlyPublicKey::from_slice(&internal).unwrap();
    let scalar = secp256k1::Scalar::from_be_bytes(tweak).unwrap();
    let (tweaked, _) = key.add_tweak(&secp, &scalar).unwrap();
    let mut spk = vec![0x51, 0x20];
    spk.extend_from_slice(&tweaked.serialize());
    spk
}

fn asset_bytes(id: u8) -> [u8; 32] {
    [id; 32]
}

fn asset_id(id: u8) -> elements::AssetId {
    elements::AssetId::from_byte_array(asset_bytes(id))
}

fn param_text(name: &str) -> Option<String> {
    Some(match name {
        "CA" => hex(&asset_bytes(CA)),
        "C" => C.to_string(),
        "PA" => hex(&asset_bytes(PA)),
        "P" => P.to_string(),
        "R" => R.to_string(),
        "E" => E.to_string(),
        "BN" => hex(&asset_bytes(BN)),
        "LN" => hex(&asset_bytes(LN)),
        "PH" => hex(&sha(PH_S)),
        "LA" => hex(&sha(LA_S)),
        "LF" => hex(&sha(LF_S)),
        "FA" => hex(&sha(FA_S)),
        "FF" => hex(&sha(FF_S)),
        _ => return None,
    })
}

/// Instantiates, satisfies and executes the contract for one transaction case.
/// Errors are prefixed by stage: compilation, arguments, witness-parsing,
/// satisfaction or execution.
pub fn run(c: &Case) -> Result<(), String> {
    let template = TemplateAst::new_with_unstable(
        SOURCE,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| format!("compilation: {e}"))?;
    let mut arguments = HashMap::new();
    for (name, ty) in template.parameters().iter() {
        let text = param_text(name.as_str()).ok_or_else(|| format!("arguments: missing {name}"))?;
        let value = Value::parse_from_str(&text, ty).map_err(|e| format!("arguments: {e}"))?;
        arguments.insert(name.clone(), value);
    }
    let program = template
        .instantiate(Arguments::from_map(arguments), false)
        .map_err(|e| format!("arguments: {e}"))?;
    let cmr = program.commit().cmr();
    let cmr_bytes: Vec<u8> = cmr.as_ref().to_vec();
    let spk = |s: &Spk| -> Vec<u8> {
        match s {
            Spk::State(a, d) => state_spk(&cmr_bytes, *a, *d),
            Spk::Raw(b) => b.to_vec(),
            Spk::Null => NULL.to_vec(),
        }
    };
    let utxos: Vec<ElementsUtxo> = c
        .inputs
        .iter()
        .map(|i| ElementsUtxo {
            script_pubkey: elements::Script::from(spk(&i.spk)),
            asset: confidential::Asset::Explicit(asset_id(i.asset)),
            value: confidential::Value::Explicit(i.amount),
        })
        .collect();
    let tx = elements::Transaction {
        version: 2,
        lock_time: elements::LockTime::from_consensus(c.lock_time),
        input: c
            .inputs
            .iter()
            .map(|_| elements::TxIn {
                sequence: elements::Sequence(0xfffffffe),
                ..Default::default()
            })
            .collect(),
        output: c
            .outputs
            .iter()
            .map(|o| elements::TxOut {
                asset: confidential::Asset::Explicit(asset_id(o.asset)),
                value: confidential::Value::Explicit(o.amount),
                script_pubkey: elements::Script::from(spk(&o.spk)),
                ..Default::default()
            })
            .collect(),
    };
    let mut ctrl = vec![0xbe];
    ctrl.extend(hex_decode(INTERNAL_HEX));
    let control = elements::taproot::ControlBlock::from_slice(&ctrl).unwrap();
    let env = ElementsEnv::new(
        Arc::new(tx),
        utxos,
        c.current,
        cmr,
        control,
        None,
        elements::BlockHash::from_byte_array([0; 32]),
    );
    let mut witnesses = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        let value = Value::parse_from_str(c.witness, ty).map_err(|e| format!("witness-parsing: {e}"))?;
        witnesses.insert(name.clone(), value);
    }
    let satisfied = program
        .satisfy(WitnessValues::from_map(witnesses))
        .map_err(|e| format!("satisfaction: {e}"))?;
    let redeem = satisfied
        .redeem()
        .prune(&env)
        .map_err(|e| format!("execution: {e}"))?;
    let mut machine = BitMachine::for_program(&redeem).map_err(|e| format!("execution: {e}"))?;
    machine.exec(&redeem, &env).map_err(|e| format!("execution: {e}"))?;
    Ok(())
}
