//! Offline execution harness for contract.simf, adapted from the bundled fixture.
//! It runs the real compiled program in a real Elements transaction environment.
#![allow(dead_code)]
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{bitcoin::secp256k1, BitMachine, Cmr};
use simplex::simplicityhl::{
    Arguments, TemplateAst, UnstableFeatures, Value, WitnessNameToValueMap, WitnessValues,
};
use std::{collections::HashMap, sync::Arc};

pub const CONTRACT: &str = include_str!("../../simf/contract.simf");
const CONTROL_BLOCK: &str = "be50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

/// Transaction environment for one execution of the contract.
#[derive(Clone, Debug)]
pub struct Env {
    pub version: u32,
    pub locktime: u32,
    /// Per input: (sequence, explicit value, outpoint vout).
    pub inputs: Vec<(u32, u64, u32)>,
    /// Index of the executing input.
    pub executing: usize,
    /// Raw annex bytes including the leading 0x50, if present.
    pub annex: Option<Vec<u8>>,
    pub genesis: [u8; 32],
    pub output_value: u64,
}

impl Default for Env {
    fn default() -> Self {
        Self {
            version: 2,
            locktime: 0,
            inputs: vec![(0xffff_fffe, 100_000, 0)],
            executing: 0,
            annex: None,
            genesis: [0x11; 32],
            output_value: 99_999,
        }
    }
}

fn environment(cmr: Cmr, e: &Env) -> ElementsEnv<Arc<elements::Transaction>> {
    let asset = confidential::Asset::Explicit(elements::AssetId::from_byte_array([1; 32]));
    let input = e
        .inputs
        .iter()
        .map(|&(sequence, _, vout)| elements::TxIn {
            previous_output: elements::OutPoint {
                txid: elements::Txid::from_byte_array([7; 32]),
                vout,
            },
            sequence: elements::Sequence(sequence),
            ..Default::default()
        })
        .collect();
    let utxos = e
        .inputs
        .iter()
        .map(|&(_, value, _)| ElementsUtxo {
            script_pubkey: elements::Script::new(),
            asset,
            value: confidential::Value::Explicit(value),
        })
        .collect();
    let tx = elements::Transaction {
        version: e.version,
        lock_time: elements::LockTime::from_consensus(e.locktime),
        input: input,
        output: vec![elements::TxOut {
            asset,
            value: confidential::Value::Explicit(e.output_value),
            ..Default::default()
        }],
    };
    let control = elements::taproot::ControlBlock::from_slice(&hex_decode(CONTROL_BLOCK)).unwrap();
    ElementsEnv::new(
        Arc::new(tx),
        utxos,
        e.executing as u32,
        cmr,
        control,
        e.annex.clone(),
        elements::BlockHash::from_byte_array(e.genesis),
    )
}

fn keypair(secret: u8) -> secp256k1::Keypair {
    let secp = secp256k1::Secp256k1::new();
    let mut bytes = [0u8; 32];
    bytes[31] = secret;
    let sk = secp256k1::SecretKey::from_slice(&bytes).unwrap();
    secp256k1::Keypair::from_secret_key(&secp, &sk)
}

/// X-only public key of deterministic test secret `secret` (secret 1 gives key A).
pub fn xonly(secret: u8) -> String {
    hex_encode(&keypair(secret).x_only_public_key().0.serialize())
}

/// BIP340 signature (hex, 64 bytes) by test secret `secret` over an arbitrary 32-byte message.
/// The contract's real digest is not computed here (see the note in tests/contract.rs).
pub fn sign_message(secret: u8, msg: [u8; 32]) -> String {
    let secp = secp256k1::Secp256k1::new();
    let msg = secp256k1::Message::from_digest(msg);
    hex_encode(secp.sign_schnorr_no_aux_rand(&msg, &keypair(secret)).as_ref())
}

/// Executes contract.simf in environment `e` with signature `sig_hex`.
/// Ok(()) on acceptance; Err("stage: message") on rejection.
pub fn evaluate(e: &Env, sig_hex: &str) -> Result<(), String> {
    let template = TemplateAst::new_with_unstable(
        CONTRACT,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|err| format!("compilation: {err}"))?;
    let program = template
        .instantiate(Arguments::from_map(HashMap::new()), false)
        .map_err(|err| format!("arguments: {err}"))?;
    let cmr = program.commit().cmr();
    let mut witnesses = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        if name.as_str() == "SIG" {
            let value = Value::parse_from_str(&format!("0x{sig_hex}"), ty)
                .map_err(|err| format!("witness-parsing: {err}"))?;
            witnesses.insert(name.clone(), value);
        }
    }
    let satisfied = program
        .satisfy(WitnessValues::from_map(witnesses))
        .map_err(|err| format!("satisfaction: {err}"))?;
    let env = environment(cmr, e);
    let redeem = satisfied
        .redeem()
        .prune(&env)
        .map_err(|err| format!("execution: {err}"))?;
    let mut machine = BitMachine::for_program(&redeem).map_err(|err| format!("execution: {err}"))?;
    machine
        .exec(&redeem, &env)
        .map(|_| ())
        .map_err(|err| format!("execution: {err}"))
}

pub fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn hex_decode(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).expect("hex digit"))
        .collect()
}
