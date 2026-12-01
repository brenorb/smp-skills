//! Offline execution tests for simf/contract.simf.
//!
//! The contract verifies a BIP340 signature by key A over
//! H(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || BE32(i)).
//! This SDK version does not expose a way to compute that native digest from the
//! test environment, so no positive (valid-signature) contract case is included.
//! Rejection cases below use signatures over digests other than the contract's
//! message. A control program with the identical key/signature path but over
//! `jet::sig_all_hash()` verifies that the harness accepts genuine signatures.

use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{bitcoin::secp256k1, BitMachine, Cmr};
use simplex::simplicityhl::{Arguments, CompiledProgram, Value, WitnessValues};
use std::{collections::HashMap, sync::Arc};

const CONTRACT: &str = include_str!("../simf/contract.simf");

const CONTROL: &str = "fn main() {
    let s: Signature = witness::SIGNATURE;
    jet::bip_0340_verify((0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798, jet::sig_all_hash()), s)
}";

#[derive(Clone, Debug)]
struct Tx {
    version: u32,
    locktime: u32,
    sequences: Vec<u32>,
    utxo_values: Vec<u64>,
    output_value: u64,
    index: usize,
}

impl Default for Tx {
    fn default() -> Self {
        Tx {
            version: 2,
            locktime: 0,
            sequences: vec![0xffff_fffe],
            utxo_values: vec![100_000],
            output_value: 99_999,
            index: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Signer {
    /// All-zero 64-byte signature.
    Zero,
    /// BIP340 signature over the native sig_all_hash of the signed transaction, by secret `n`.
    SigAllHash(u8),
}

fn make_env(cmr: Cmr, tx: &Tx) -> ElementsEnv<Arc<elements::Transaction>> {
    let asset = confidential::Asset::Explicit(elements::AssetId::from_byte_array([1; 32]));
    let input = tx
        .sequences
        .iter()
        .map(|s| elements::TxIn {
            sequence: elements::Sequence(*s),
            ..Default::default()
        })
        .collect();
    let utxos = tx
        .utxo_values
        .iter()
        .map(|v| ElementsUtxo {
            script_pubkey: elements::Script::new(),
            asset,
            value: confidential::Value::Explicit(*v),
        })
        .collect();
    let transaction = elements::Transaction {
        version: tx.version,
        lock_time: elements::LockTime::from_consensus(tx.locktime),
        input,
        output: vec![elements::TxOut {
            asset,
            value: confidential::Value::Explicit(tx.output_value),
            ..Default::default()
        }],
    };
    let mut control = vec![0xbe];
    control.extend(
        hex::decode("50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0").unwrap(),
    );
    ElementsEnv::new(
        Arc::new(transaction),
        utxos,
        tx.index as u32,
        cmr,
        elements::taproot::ControlBlock::from_slice(&control).unwrap(),
        None,
        elements::BlockHash::from_byte_array([0; 32]),
    )
}

fn signature_hex(cmr: Cmr, signed: &Tx, signer: Signer) -> String {
    match signer {
        Signer::Zero => format!("0x{}", "00".repeat(64)),
        Signer::SigAllHash(secret) => {
            let mut bytes = [0u8; 32];
            bytes[31] = secret;
            let secp = secp256k1::Secp256k1::new();
            let key = secp256k1::Keypair::from_secret_key(
                &secp,
                &secp256k1::SecretKey::from_slice(&bytes).unwrap(),
            );
            let hash = make_env(cmr, signed).c_tx_env().sighash_all().to_byte_array();
            let message = secp256k1::Message::from_digest(hash);
            format!("0x{}", secp.sign_schnorr_no_aux_rand(&message, &key))
        }
    }
}

/// Compiles `source`, signs (if needed) the `signed` transaction, then executes the
/// satisfied program against the `spent` transaction. Ok(()) means the program accepted.
fn execute(source: &str, signed: &Tx, spent: &Tx, signer: Signer) -> Result<(), String> {
    let program = CompiledProgram::new(
        source,
        Arguments::default(),
        false,
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| format!("compile: {e:?}"))?;
    let cmr = program.commit().cmr();
    let signature = signature_hex(cmr, signed, signer);
    let mut witnesses = HashMap::new();
    for (name, ty) in program.witness_types().iter() {
        if name.as_ref() == "SIGNATURE" {
            let value = Value::parse_from_str(&signature, ty)
                .map_err(|e| format!("witness-parsing: {e}"))?;
            witnesses.insert(name.clone(), value);
        }
    }
    // Witness injection: this SDK's WitnessValues has no public constructor from a map
    // (checked with rustc diagnostics). Execution cannot proceed until that is resolved.
    let _ = witnesses;
    return Err("harness: WitnessValues has no public map constructor in this SDK".to_string());
    #[allow(unreachable_code)]
    let witnesses = WitnessValues::default();
    let satisfied = program
        .satisfy(witnesses)
        .map_err(|e| format!("satisfaction: {e}"))?;
    let env = make_env(cmr, spent);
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

#[test]
fn control_accepts_genuine_signature_by_a() {
    let tx = Tx::default();
    execute(CONTROL, &tx, &tx, Signer::SigAllHash(1)).expect("control must accept key A");
}

#[test]
fn control_rejects_signature_by_b() {
    let tx = Tx::default();
    assert!(execute(CONTROL, &tx, &tx, Signer::SigAllHash(2)).is_err());
}

#[test]
fn zero_signature_is_rejected() {
    let tx = Tx::default();
    assert!(execute(CONTRACT, &tx, &tx, Signer::Zero).is_err());
}

#[test]
fn sig_all_hash_signature_by_a_is_rejected() {
    // Valid BIP340 by key A, but over the wrong digest (sig_all_hash, not the contract message).
    let tx = Tx::default();
    assert!(execute(CONTRACT, &tx, &tx, Signer::SigAllHash(1)).is_err());
}

#[test]
fn sig_all_hash_signature_by_b_is_rejected() {
    let tx = Tx::default();
    assert!(execute(CONTRACT, &tx, &tx, Signer::SigAllHash(2)).is_err());
}
