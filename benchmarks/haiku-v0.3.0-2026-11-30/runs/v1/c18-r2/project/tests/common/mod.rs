//! Offline execution harness for `simf/contract.simf`.
//!
//! Adapted from the skill's generic fixture. The contract signs its own message
//! `H(P || inputs_hash || input_utxos_hash || output_hash(i) || BE32(i))`, not
//! `sig_all_hash`, and that message cannot be read into Rust (see `probe_message`).
//! Therefore:
//!   * `evaluate_digest` signs an arbitrary 32-byte digest with a chosen test key and
//!     runs the real contract; any such signature must be rejected because it does not
//!     sign the contract's message (no native message value is needed).
//!   * `evaluate` (native message) is used by the `#[ignore]`d acceptance/binding tests.
//! Test secret key 1 has x-only public key A = 79be66...1798 (the generator point).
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

/// One field changed between signing and verification (native-message tests only).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    None,
    OutputValue,
    OtherOutputValue,
    OutputNonce,
    UtxoValue,
    LockTime,
    Version,
    Sequence,
    Index,
    Leaf,
}

#[derive(Clone, Copy, Debug)]
pub struct Tx {
    pub locktime: u32,
    pub sequence: u32,
    pub version: u32,
    pub outputs: usize,
    pub other_input: bool,
    pub index: u32,
}

impl Default for Tx {
    fn default() -> Self {
        Self {
            locktime: 0,
            sequence: 0xffff_fffe,
            version: 2,
            outputs: 1,
            other_input: false,
            index: 0,
        }
    }
}

#[derive(Debug)]
pub struct Failure {
    pub stage: &'static str,
    pub message: String,
}

type Env = ElementsEnv<Arc<elements::Transaction>>;

fn hex_bytes(text: &str) -> Vec<u8> {
    let t = text.trim_start_matches("0x");
    (0..t.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap())
        .collect()
}

fn keypair(n: u8) -> secp256k1::Keypair {
    let secp = secp256k1::Secp256k1::new();
    let mut bytes = [0; 32];
    bytes[31] = n;
    let secret = secp256k1::SecretKey::from_slice(&bytes).unwrap();
    secp256k1::Keypair::from_secret_key(&secp, &secret)
}

/// x-only public key (32 bytes, lowercase hex) of test secret `n`.
pub fn xonly_hex(n: u8) -> String {
    let (xonly, _) = keypair(n).x_only_public_key();
    format!("{xonly}")
}

/// Builds the spending environment. `cmr` is the executing leaf commitment (affects E).
fn environment(cmr: Cmr, tx: &Tx, index: u32, change: Change) -> Env {
    let n_inputs = if tx.other_input { 2 } else { 1 };
    let inputs: Vec<elements::TxIn> = (0..n_inputs)
        .map(|i| elements::TxIn {
            sequence: elements::Sequence(if i == 0 && change == Change::Sequence {
                tx.sequence - 1
            } else {
                tx.sequence
            }),
            ..Default::default()
        })
        .collect();
    let asset = confidential::Asset::Explicit(elements::AssetId::from_byte_array([1; 32]));
    let utxos = (0..n_inputs)
        .map(|i| ElementsUtxo {
            script_pubkey: elements::Script::new(),
            asset,
            value: confidential::Value::Explicit(
                if i == 0 && change == Change::UtxoValue {
                    100_001
                } else {
                    100_000
                },
            ),
        })
        .collect();
    let output = (0..tx.outputs)
        .map(|j| {
            let mut out = elements::TxOut {
                asset,
                value: confidential::Value::Explicit(1_000 + j as u64),
                nonce: confidential::Nonce::Null,
                script_pubkey: elements::Script::new(),
                witness: elements::TxOutWitness::default(),
            };
            if j == 0 && change == Change::OutputValue {
                out.value = confidential::Value::Explicit(1_001);
            }
            if j == 1 && change == Change::OtherOutputValue {
                out.value = confidential::Value::Explicit(9_999);
            }
            if j == 0 && change == Change::OutputNonce {
                out.nonce = confidential::Nonce::Explicit([7; 32]);
            }
            out
        })
        .collect();
    let tx_native = elements::Transaction {
        version: if change == Change::Version {
            tx.version + 1
        } else {
            tx.version
        },
        lock_time: elements::LockTime::from_consensus(if change == Change::LockTime {
            tx.locktime + 1
        } else {
            tx.locktime
        }),
        input: inputs,
        output,
    };
    let mut ctrl = vec![0xbe];
    ctrl.extend(hex_bytes(
        "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0",
    ));
    ElementsEnv::new(
        Arc::new(tx_native),
        utxos,
        index,
        cmr,
        elements::taproot::ControlBlock::from_slice(&ctrl).unwrap(),
        None,
        elements::BlockHash::from_byte_array([0; 32]),
    )
}

/// The probe: the contract with the witness and final BIP340 check removed and the
/// message as the tail expression. Kept for the native-message path; it does not compile
/// because SimplicityHL `main` must have unit output (`probe_message` reports this).
pub fn probe_source() -> String {
    let stripped = CONTRACT.replace("    let sig: Signature = witness::SIG;\n", "");
    let probe = stripped
        .replace("    jet::bip_0340_verify((key_a, msg), sig);", "    msg")
        .replace("fn main() {", "fn main() -> Message {");
    assert!(
        !probe.contains("witness::SIG") && probe.contains("    msg\n}"),
        "probe transformation did not apply"
    );
    probe
}

fn probe_message(env: &Env) -> Result<[u8; 32], String> {
    let source = probe_source();
    let template = TemplateAst::new_with_unstable(
        source.as_str(),
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| format!("probe compile: {e}"))?;
    let program = template
        .instantiate(Arguments::from_map(HashMap::new()), false)
        .map_err(|e| format!("probe arguments: {e}"))?;
    let satisfied = program
        .satisfy(WitnessValues::from_map(HashMap::new()))
        .map_err(|e| format!("probe satisfaction: {e}"))?;
    let redeem = satisfied
        .redeem()
        .prune(env)
        .map_err(|e| format!("probe prune: {e}"))?;
    let mut machine = BitMachine::for_program(&redeem).map_err(|e| format!("probe: {e}"))?;
    let out = machine
        .exec(&redeem, env)
        .map_err(|e| format!("probe exec: {e}"))?;
    let text = format!("{out:?}");
    Err(format!("probe output is not readable as a 32-byte value: {text}"))
}

/// Shared runner: `sign` produces the witness signature hex from the signing env
/// (`None` = zero signature). The contract is executed in the verifying env.
fn run(
    source: &str,
    tx: Tx,
    change: Change,
    sign: &dyn Fn(&Env) -> Result<Option<String>, Failure>,
) -> Result<(), Failure> {
    let template = TemplateAst::new_with_unstable(
        source,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| Failure {
        stage: "compilation",
        message: e.to_string(),
    })?;
    let program = template
        .instantiate(Arguments::from_map(HashMap::new()), false)
        .map_err(|e| Failure {
            stage: "arguments",
            message: e.to_string(),
        })?;
    let cmr = program.commit().cmr();
    let sign_env = environment(cmr, &tx, tx.index, Change::None);
    let signature = sign(&sign_env)?.unwrap_or_else(|| "00".repeat(64));

    let verify_index = if change == Change::Index {
        tx.index + 1
    } else {
        tx.index
    };
    let verify_env = environment(cmr, &tx, verify_index, change);

    let mut witnesses = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        if name.as_str() == "SIG" {
            witnesses.insert(
                name.clone(),
                Value::parse_from_str(&format!("0x{signature}"), ty).map_err(|e| Failure {
                    stage: "witness-parsing",
                    message: e.to_string(),
                })?,
            );
        }
    }
    let satisfied = program
        .satisfy(WitnessValues::from_map(witnesses))
        .map_err(|e| Failure {
            stage: "satisfaction",
            message: e.to_string(),
        })?;
    let exec_fail = |message: String| Failure {
        stage: "execution",
        message,
    };
    let redeem = satisfied
        .redeem()
        .prune(&verify_env)
        .map_err(|e| exec_fail(format!("prune: {e}")))?;
    let mut machine =
        BitMachine::for_program(&redeem).map_err(|e| exec_fail(format!("machine: {e}")))?;
    machine
        .exec(&redeem, &verify_env)
        .map(|_| ())
        .map_err(|e| exec_fail(format!("exec: {e}")))
}

/// Native-message path: signs the contract's message with test secret `signer`
/// (1 = key A). NOT runnable here: the message cannot be read (see `probe_message`), so
/// this returns a `probe` failure. Used only by `#[ignore]`d tests.
pub fn evaluate(source: &str, tx: Tx, change: Change, signer: u8) -> Result<(), Failure> {
    run(source, tx, change, &|env: &Env| {
        if signer == 0 || tx.outputs == 0 {
            return Ok(None);
        }
        let msg = probe_message(env).map_err(|message| Failure {
            stage: "probe",
            message,
        })?;
        let secp = secp256k1::Secp256k1::new();
        let message = secp256k1::Message::from_digest(msg);
        Ok(Some(format!(
            "{}",
            secp.sign_schnorr_no_aux_rand(&message, &keypair(signer))
        )))
    })
}

/// Signs a caller-chosen 32-byte digest with test secret `secret`, then runs the contract.
/// The digest is NOT the contract's message, so a correct contract must reject.
pub fn evaluate_digest(source: &str, tx: Tx, secret: u8, digest: [u8; 32]) -> Result<(), Failure> {
    run(source, tx, Change::None, &|_env: &Env| {
        let secp = secp256k1::Secp256k1::new();
        let message = secp256k1::Message::from_digest(digest);
        Ok(Some(format!(
            "{}",
            secp.sign_schnorr_no_aux_rand(&message, &keypair(secret))
        )))
    })
}

/// Zeroed 64-byte signature, no message needed.
pub fn evaluate_zero_signature(source: &str, tx: Tx) -> Result<(), Failure> {
    run(source, tx, Change::None, &|_env: &Env| Ok(None))
}
