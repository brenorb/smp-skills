//! Offline execution tests for simf/contract.simf (key A authorizes the indexed output).
//!
//! LIMITATION: the policy message H(P || inputs_hash || input_utxos_hash || output_hash(i) || BE32(i))
//! uses native jet values (genesis, tap_env_hash, inputs_hash, input_utxos_hash, output_hash).
//! This offline harness cannot read those values (the ElementsEnv exposes no accessors and SimplicityHL
//! `main` cannot return a value), so no acceptance test can sign the exact message. Tests here are
//! rejection tests only: each uses a well-formed Schnorr signature over a digest that is NOT the policy
//! message, or no valid signature at all.
#![allow(dead_code)]

use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{BitMachine, Cmr, bitcoin::secp256k1};
use simplex::simplicityhl::{
    Arguments, TemplateAst, UnstableFeatures, Value, WitnessNameToValueMap, WitnessValues,
};
use std::{collections::HashMap, sync::Arc};

const CONTRACT: &str = include_str!("../simf/contract.simf");
const KEY_A: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const SEQ_FINAL_OFF: u32 = 0xfffffffe;

#[derive(Clone)]
struct Spend {
    version: u32,
    locktime: u32,
    sequences: Vec<u32>,
    index: u32,
    /// Output values; each output has an empty script and an explicit value.
    output_values: Vec<u64>,
}

impl Default for Spend {
    fn default() -> Self {
        Self {
            version: 2,
            locktime: 0,
            sequences: vec![SEQ_FINAL_OFF],
            index: 0,
            output_values: vec![99_999],
        }
    }
}

fn build_env(cmr: Cmr, s: &Spend) -> ElementsEnv<Arc<elements::Transaction>> {
    let asset = confidential::Asset::Explicit(elements::AssetId::from_byte_array([1; 32]));
    let inputs: Vec<elements::TxIn> = s
        .sequences
        .iter()
        .map(|&q| elements::TxIn {
            sequence: elements::Sequence(q),
            ..Default::default()
        })
        .collect();
    let utxos = s
        .sequences
        .iter()
        .map(|_| ElementsUtxo {
            script_pubkey: elements::Script::new(),
            asset,
            value: confidential::Value::Explicit(100_000),
        })
        .collect();
    let outputs = s
        .output_values
        .iter()
        .map(|&v| elements::TxOut {
            asset,
            value: confidential::Value::Explicit(v),
            ..Default::default()
        })
        .collect();
    let tx = elements::Transaction {
        version: s.version,
        lock_time: elements::LockTime::from_consensus(s.locktime),
        input: inputs,
        output: outputs,
    };
    let mut ctrl = vec![0xbe];
    ctrl.extend(
        hex::decode("50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0").unwrap(),
    );
    ElementsEnv::new(
        Arc::new(tx),
        utxos,
        s.index,
        cmr,
        elements::taproot::ControlBlock::from_slice(&ctrl).unwrap(),
        None,
        elements::BlockHash::from_byte_array([0; 32]),
    )
}

fn keypair(secret: u8) -> secp256k1::Keypair {
    let secp = secp256k1::Secp256k1::new();
    let mut bytes = [0; 32];
    bytes[31] = secret;
    let sk = secp256k1::SecretKey::from_slice(&bytes).unwrap();
    secp256k1::Keypair::from_secret_key(&secp, &sk)
}

/// Well-formed BIP340 signature over an arbitrary 32-byte digest (not the policy message).
fn schnorr_over(digest: [u8; 32], secret: u8) -> String {
    let secp = secp256k1::Secp256k1::new();
    let m = secp256k1::Message::from_digest(digest);
    format!("0x{}", secp.sign_schnorr_no_aux_rand(&m, &keypair(secret)))
}

/// Instantiates the contract with AUTH_KEY = A, supplies witness SIG, and executes it in `exec`.
/// Err("stage: message") on any failure.
fn run(exec: &Spend, sig: &str) -> Result<(), String> {
    let template = TemplateAst::new_with_unstable(
        CONTRACT,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| format!("compilation: {e}"))?;
    let mut arguments = HashMap::new();
    for (name, ty) in template.parameters().iter() {
        let text = match name.as_str() {
            "AUTH_KEY" => format!("0x{KEY_A}"),
            other => return Err(format!("arguments: unexpected parameter {other}")),
        };
        let value = Value::parse_from_str(&text, ty).map_err(|e| format!("arguments: {e}"))?;
        arguments.insert(name.clone(), value);
    }
    let program = template
        .instantiate(Arguments::from_map(arguments), false)
        .map_err(|e| format!("arguments: {e}"))?;
    let cmr = program.commit().cmr();
    let mut witnesses = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        if name.as_str() == "SIG" {
            let value =
                Value::parse_from_str(sig, ty).map_err(|e| format!("witness-parsing: {e}"))?;
            witnesses.insert(name.clone(), value);
        }
    }
    let satisfied = program
        .satisfy(WitnessValues::from_map(witnesses))
        .map_err(|e| format!("satisfaction: {e}"))?;
    let env = build_env(cmr, exec);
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

fn assert_rejected(exec: &Spend, sig: &str) {
    match run(exec, sig) {
        Ok(()) => panic!("spend was accepted but must be rejected"),
        Err(e) => assert!(e.starts_with("execution:"), "wrong rejection stage: {e}"),
    }
}

const WRONG_DIGEST: [u8; 32] = [0x11; 32];

#[test]
fn key_a_is_secret_one_x_only() {
    let x = keypair(1).x_only_public_key().0.serialize();
    assert_eq!(hex::encode(x), KEY_A);
}

#[test]
fn rejects_all_zero_signature() {
    let zero = format!("0x{}", "00".repeat(64));
    assert_rejected(&Spend::default(), &zero);
}

#[test]
fn rejects_valid_signature_over_wrong_digest() {
    // A well-formed signature by key A, but over a digest other than the policy message.
    let sig = schnorr_over(WRONG_DIGEST, 1);
    assert_rejected(&Spend::default(), &sig);
}

#[test]
fn rejects_signature_by_other_key() {
    let sig = schnorr_over(WRONG_DIGEST, 2);
    assert_rejected(&Spend::default(), &sig);
}

#[test]
fn rejects_when_indexed_output_is_absent() {
    // Current index 1 with only one output. Because the signature is also invalid for the
    // policy message, this test cannot isolate the missing-output check from the signature check.
    let exec = Spend {
        sequences: vec![SEQ_FINAL_OFF, SEQ_FINAL_OFF],
        index: 1,
        output_values: vec![99_999],
        ..Spend::default()
    };
    assert_rejected(&exec, &schnorr_over(WRONG_DIGEST, 1));
}
