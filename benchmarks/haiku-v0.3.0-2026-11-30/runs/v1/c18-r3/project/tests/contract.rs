//! Offline execution tests for simf/contract.simf.
//!
//! Each case builds an Elements transaction environment, instantiates the contract with
//! AUTH_KEY = A, supplies a witness AUTH_SIG, and runs the satisfied program in a BitMachine.
//!
//! LIMITATION: the contract signs a custom digest (H(P || inputs_hash || input_utxos_hash ||
//! output_hash(i) || BE32(i))) whose native jet values are not exposed by the SDK's
//! ElementsEnv, and a test-only probe cannot return it (SimplicityHL requires unit main).
//! So no test here produces a valid signature over that digest; acceptance of a correctly
//! signed spend is NOT exercised. The tests below check rejection of invalid, wrong-message,
//! and wrong-key signatures, and of a missing indexed output.

use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential, taproot::ControlBlock, Script, Transaction, TxIn, TxOut};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{bitcoin::secp256k1, BitMachine, Cmr};
use simplex::simplicityhl::{
    Arguments, CompiledProgram, TemplateAst, UnstableFeatures, Value, WitnessNameToValueMap,
    WitnessValues,
};
use std::{collections::HashMap, sync::Arc};

const SOURCE: &str = include_str!("../simf/contract.simf");
/// Fixed authorization key A (x-only public key of secret scalar 1).
const A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
/// Internal key of the tap leaf used by the test environment.
const INTERNAL_HEX: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

#[derive(Clone)]
struct Tx {
    version: u32,
    locktime: u32,
    sequences: Vec<u32>,
    outputs: Vec<TxOut>,
    utxo_value: u64,
}

fn out(value: u64) -> TxOut {
    TxOut {
        asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array([1; 32])),
        value: confidential::Value::Explicit(value),
        ..Default::default()
    }
}

/// One non-final input, `outputs` outputs.
fn base(outputs: usize) -> Tx {
    Tx {
        version: 2,
        locktime: 0,
        sequences: vec![0xffff_fffe],
        outputs: (0..outputs).map(|k| out(99_999 - k as u64)).collect(),
        utxo_value: 100_000,
    }
}

fn env_for(tx: &Tx, cmr: Cmr, index: u32) -> ElementsEnv<Arc<Transaction>> {
    let input = tx
        .sequences
        .iter()
        .map(|s| TxIn {
            sequence: elements::Sequence(*s),
            ..Default::default()
        })
        .collect();
    let utxos = tx
        .sequences
        .iter()
        .map(|_| ElementsUtxo {
            script_pubkey: Script::new(),
            asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array([1; 32])),
            value: confidential::Value::Explicit(tx.utxo_value),
        })
        .collect();
    let transaction = Transaction {
        version: tx.version,
        lock_time: elements::LockTime::from_consensus(tx.locktime),
        input,
        output: tx.outputs.clone(),
    };
    let mut ctrl = vec![0xbe];
    ctrl.extend(hex::decode(INTERNAL_HEX).unwrap());
    ElementsEnv::new(
        Arc::new(transaction),
        utxos,
        index,
        cmr,
        ControlBlock::from_slice(&ctrl).unwrap(),
        None,
        elements::BlockHash::from_byte_array([0; 32]),
    )
}

fn template(source: &str) -> TemplateAst {
    TemplateAst::new_with_unstable(source, &UnstableFeatures::all(), Box::new(ElementsJetHinter))
        .unwrap_or_else(|e| panic!("compilation failed: {e}"))
}

/// Contract instance with AUTH_KEY = A.
fn instance(template: &TemplateAst) -> CompiledProgram {
    let mut arguments = HashMap::new();
    for (name, ty) in template.parameters().iter() {
        assert_eq!(name.as_str(), "AUTH_KEY", "unexpected parameter {name}");
        arguments.insert(
            name.clone(),
            Value::parse_from_str(A, ty).expect("parse AUTH_KEY"),
        );
    }
    template
        .instantiate(Arguments::from_map(arguments), false)
        .expect("instantiate")
}

fn cmr_of(source: &str) -> Cmr {
    instance(&template(source)).commit().cmr()
}

/// A 64-byte all-zero signature (never valid).
fn zero_sig() -> String {
    format!("0x{}", "00".repeat(64))
}

/// BIP340 signature over `digest` by the key of secret scalar `secret`.
fn sign(secret: u8, digest: [u8; 32]) -> String {
    let secp = secp256k1::Secp256k1::new();
    let mut bytes = [0; 32];
    bytes[31] = secret;
    let key = secp256k1::Keypair::from_secret_key(
        &secp,
        &secp256k1::SecretKey::from_slice(&bytes).unwrap(),
    );
    let message = secp256k1::Message::from_digest(digest);
    format!("0x{}", secp.sign_schnorr_no_aux_rand(&message, &key))
}

/// Executes the contract on `exec` at `index` with the given witness signature.
/// Errors carry a stage prefix: satisfaction or execution.
fn spend(source: &str, signature: &str, exec: &Tx, index: u32) -> Result<(), String> {
    let template = template(source);
    let program = instance(&template);
    let env = env_for(exec, program.commit().cmr(), index);
    let mut witnesses = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        assert_eq!(name.as_str(), "AUTH_SIG", "unexpected witness {name}");
        witnesses.insert(
            name.clone(),
            Value::parse_from_str(signature, ty).map_err(|e| format!("witness: {e}"))?,
        );
    }
    let satisfied = program
        .satisfy(WitnessValues::from_map(witnesses))
        .map_err(|e| format!("satisfaction: {e}"))?;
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

/// Digest of the transaction's native sighash (the ordinary sig_all digest, not the contract's).
fn sighash_all(tx: &Tx, index: u32) -> [u8; 32] {
    let env = env_for(tx, cmr_of(SOURCE), index);
    env.c_tx_env().sighash_all().to_byte_array()
}

fn assert_rejected_in_execution(result: Result<(), String>) {
    match result {
        Ok(()) => panic!("spend was accepted but must be rejected"),
        Err(e) => assert!(e.starts_with("execution:"), "unexpected failure stage: {e}"),
    }
}

#[test]
fn key_a_is_secret_one() {
    let secp = secp256k1::Secp256k1::new();
    let mut bytes = [0; 32];
    bytes[31] = 1;
    let key = secp256k1::Keypair::from_secret_key(
        &secp,
        &secp256k1::SecretKey::from_slice(&bytes).unwrap(),
    );
    assert_eq!(
        format!("0x{}", key.x_only_public_key().0),
        A,
        "test key 1 must equal the fixed AUTH_KEY A"
    );
}

#[test]
fn rejects_all_zero_signature() {
    let tx = base(1);
    assert_rejected_in_execution(spend(SOURCE, &zero_sig(), &tx, 0));
}

#[test]
fn rejects_ordinary_sighash_all_signature_by_key_a() {
    let tx = base(1);
    let sig = sign(1, sighash_all(&tx, 0));
    assert_rejected_in_execution(spend(SOURCE, &sig, &tx, 0));
}

#[test]
fn rejects_signature_by_other_key() {
    let tx = base(1);
    let sig = sign(2, sighash_all(&tx, 0));
    assert_rejected_in_execution(spend(SOURCE, &sig, &tx, 0));
}

#[test]
fn rejects_signature_over_unrelated_message() {
    let tx = base(1);
    let sig = sign(1, [0x42; 32]);
    assert_rejected_in_execution(spend(SOURCE, &sig, &tx, 0));
}

#[test]
fn rejects_when_indexed_output_is_missing() {
    // Input index 1 with a single output: output_hash(1) does not exist.
    let tx = base(1);
    assert_rejected_in_execution(spend(SOURCE, &zero_sig(), &tx, 1));
}
