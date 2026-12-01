//! Offline execution tests for simf/contract.simf (custom Schnorr gate, fixed key A).
//!
//! The contract verifies BIP340 over H(G||G||BE32(V)||BE32(L)||E||input_hash(i)
//! ||input_utxo_hash(i)||outputs_hash||issuances_hash||output_surjection_proofs_hash).
//! The generic fixture signs only the native `sig_all_hash`, so this file has its
//! own environment/execution path.
//!
//! LIMITATION: this harness cannot obtain the custom digest value. SimplicityHL
//! rejects a `main` with a return value (`MainNoOutput`), so a probe program cannot
//! expose `custom_message()` to Rust. Every test that must produce a valid signature
//! over the custom digest is therefore `#[ignore]`d. The remaining tests exercise
//! the rejection paths that do not depend on that digest.

use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{bitcoin::secp256k1, BitMachine, Cmr};
use simplex::simplicityhl::{
    Arguments, TemplateAst, UnstableFeatures, Value, WitnessNameToValueMap, WitnessValues,
};
use std::{collections::HashMap, sync::Arc};

const SOURCE: &str = include_str!("../simf/contract.simf");
/// Fixed key A = x(G); its secret key is 1 (test-only).
const KEY_A: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const SIGNER_A: usize = 1;
const SIGNER_OTHER: usize = 2;
const NO_CUSTOM_DIGEST: &str =
    "custom digest not extractable in this harness: SimplicityHL main cannot return a value";

#[derive(Clone, Copy, Debug)]
struct Tx {
    locktime: u32,
    sequence: u32,
    version: u32,
    other_sequence: Option<u32>,
    mutate_output: bool,
}

impl Default for Tx {
    fn default() -> Self {
        Self {
            locktime: 0,
            sequence: 0xfffffffe,
            version: 2,
            other_sequence: None,
            mutate_output: false,
        }
    }
}

fn environment(cmr: Cmr, tx: Tx) -> ElementsEnv<Arc<elements::Transaction>> {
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
            value: confidential::Value::Explicit(if tx.mutate_output { 99_998 } else { 99_999 }),
            ..Default::default()
        }],
    };
    let mut ctrl = vec![0xbe];
    ctrl.extend(hex_bytes("50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0"));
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

fn hex_bytes(text: &str) -> Vec<u8> {
    let text = text.trim_start_matches("0x");
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).expect("hex"))
        .collect()
}

/// Test-only key `index` (secret = index); key 1 is A, key 2 is B.
fn secret(index: usize) -> secp256k1::Keypair {
    let secp = secp256k1::Secp256k1::new();
    let mut bytes = [0; 32];
    bytes[31] = index as u8;
    let sk = secp256k1::SecretKey::from_slice(&bytes).unwrap();
    secp256k1::Keypair::from_secret_key(&secp, &sk)
}

#[derive(Debug)]
struct Failure {
    stage: &'static str,
    message: String,
}

fn fail(stage: &'static str, e: impl std::fmt::Display) -> Failure {
    Failure { stage, message: e.to_string() }
}

/// Native-digest spend: signs `sig_all_hash` of `sign_tx` with `signer`, executes in `exec_tx`.
/// This is the only signing path this harness can execute end to end.
fn spend_native(
    sign_tx: Tx,
    exec_tx: Tx,
    signer: usize,
    forged: Option<String>,
    with_witness: bool,
) -> Result<(), Failure> {
    let template = TemplateAst::new_with_unstable(
        SOURCE,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| fail("compilation", e))?;
    let mut arguments = HashMap::new();
    for (name, ty) in template.parameters().iter() {
        let value = Value::parse_from_str(&format!("0x{KEY_A}"), ty)
            .map_err(|e| fail("arguments", e))?;
        arguments.insert(name.clone(), value);
    }
    let program = template
        .instantiate(Arguments::from_map(arguments), false)
        .map_err(|e| fail("arguments", e))?;
    let cmr = program.commit().cmr();
    let digest = environment(cmr, sign_tx).c_tx_env().sighash_all().to_byte_array();
    let secp = secp256k1::Secp256k1::new();
    let message = secp256k1::Message::from_digest(digest);
    let signature = forged
        .unwrap_or_else(|| format!("0x{}", secp.sign_schnorr_no_aux_rand(&message, &secret(signer))));
    let mut witnesses = HashMap::new();
    if with_witness {
        for (name, ty) in template.witness_types().iter() {
            let value = Value::parse_from_str(&signature, ty).map_err(|e| fail("witness-parsing", e))?;
            witnesses.insert(name.clone(), value);
        }
    }
    let satisfied = program
        .satisfy(WitnessValues::from_map(witnesses))
        .map_err(|e| fail("satisfaction", e))?;
    let env = environment(cmr, exec_tx);
    let redeem = satisfied.redeem().prune(&env).map_err(|e| fail("execution", e))?;
    let mut machine = BitMachine::for_program(&redeem).map_err(|e| fail("execution", e))?;
    machine.exec(&redeem, &env).map(|_| ()).map_err(|e| fail("execution", e))
}

#[test]
fn rejects_signature_over_native_sighash() {
    // A valid BIP340 signature over the wrong digest must not satisfy the custom-message gate.
    let err = spend_native(Tx::default(), Tx::default(), SIGNER_A, None, true).unwrap_err();
    assert_eq!(err.stage, "execution", "{err:?}");
}

#[test]
fn rejects_zero_signature() {
    let zero = format!("0x{}", "00".repeat(64));
    let err = spend_native(Tx::default(), Tx::default(), SIGNER_A, Some(zero), true).unwrap_err();
    assert_eq!(err.stage, "execution", "{err:?}");
}

#[test]
fn rejects_malformed_signature_encoding() {
    let err = spend_native(Tx::default(), Tx::default(), SIGNER_A, Some("0x00".into()), true)
        .unwrap_err();
    assert_eq!(err.stage, "witness-parsing", "{err:?}");
}

#[test]
fn rejects_missing_witness() {
    let err = spend_native(Tx::default(), Tx::default(), SIGNER_A, None, false).unwrap_err();
    assert_eq!(err.stage, "satisfaction", "{err:?}");
}

#[test]
#[ignore = "NO_CUSTOM_DIGEST: acceptance over H(P||...) cannot be produced by this harness"]
fn accepts_key_a_signature_over_custom_digest() {
    unreachable!("{NO_CUSTOM_DIGEST}")
}

#[test]
#[ignore = "NO_CUSTOM_DIGEST: wrong-key rejection needs a signature over the custom digest"]
fn rejects_signature_by_other_key() {
    let _ = SIGNER_OTHER;
    unreachable!("{NO_CUSTOM_DIGEST}")
}

#[test]
#[ignore = "NO_CUSTOM_DIGEST: output-mutation rejection needs a signature over the custom digest"]
fn rejects_output_altered_after_signing() {
    unreachable!("{NO_CUSTOM_DIGEST}")
}

#[test]
#[ignore = "NO_CUSTOM_DIGEST: added-input rejection needs a signature over the custom digest"]
fn rejects_added_input_after_signing() {
    unreachable!("{NO_CUSTOM_DIGEST}")
}

#[test]
#[ignore = "NO_CUSTOM_DIGEST: sequence-change rejection needs a signature over the custom digest"]
fn rejects_changed_sequence_after_signing() {
    unreachable!("{NO_CUSTOM_DIGEST}")
}

#[test]
#[ignore = "NO_CUSTOM_DIGEST: locktime-change rejection needs a signature over the custom digest"]
fn rejects_changed_locktime_after_signing() {
    unreachable!("{NO_CUSTOM_DIGEST}")
}

#[test]
#[ignore = "NO_CUSTOM_DIGEST: version-change rejection needs a signature over the custom digest"]
fn rejects_changed_version_after_signing() {
    unreachable!("{NO_CUSTOM_DIGEST}")
}
