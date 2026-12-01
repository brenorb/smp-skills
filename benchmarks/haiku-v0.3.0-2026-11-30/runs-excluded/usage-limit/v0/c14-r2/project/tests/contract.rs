//! Offline execution tests for `simf/contract.simf`.
//!
//! The contract verifies a BIP340 signature (key A) over
//! H(G || G || BE32(V) || BE32(L) || E || input_hash(i) || input_utxo_hash(i)
//!   || outputs_hash || issuances_hash || output_surjection_proofs_hash).
//! The native components are obtained by executing small probe programs in
//! the same Elements environment (same executing-leaf CMR, same transaction);
//! the expected digest is then assembled and hashed in Rust and signed.

use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential, hashes::Hash, hashes::sha256};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{bitcoin::secp256k1, BitMachine, Cmr};
use simplex::simplicityhl::{Arguments, TemplateProgram, UnstableFeatures, Value, WitnessValues};
use std::{collections::HashMap, sync::Arc};

const CONTRACT: &str = include_str!("../simf/contract.simf");

const PROBE_GENESIS: &str = "fn main() -> u256 { jet::genesis_block_hash() }";
const PROBE_TAP_ENV: &str = "fn main() -> u256 { jet::tap_env_hash() }";
const PROBE_INPUT_HASH: &str = "fn main() -> u256 { unwrap(jet::input_hash(0)) }";
const PROBE_INPUT_UTXO_HASH: &str = "fn main() -> u256 { unwrap(jet::input_utxo_hash(0)) }";
const PROBE_OUTPUTS_HASH: &str = "fn main() -> u256 { jet::outputs_hash() }";
const PROBE_ISSUANCES_HASH: &str = "fn main() -> u256 { jet::issuances_hash() }";
const PROBE_SURJECTION_HASH: &str = "fn main() -> u256 { jet::output_surjection_proofs_hash() }";

type Env = ElementsEnv<Arc<elements::Transaction>>;

/// Transaction fields controlled by the test (the environment, not the witness).
#[derive(Clone, Debug)]
struct Tx {
    version: u32,
    locktime: u32,
    sequences: Vec<u32>,
    output_value: u64,
}

impl Default for Tx {
    fn default() -> Self {
        Self {
            version: 2,
            locktime: 0,
            sequences: vec![0xfffffffe],
            output_value: 99_999,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// Signature over the custom digest H(...) computed from the environment.
    Custom,
    /// Signature over the native sighash_all (wrong message).
    SighashAll,
    /// All-zero 64-byte signature.
    Invalid,
    /// No SIG witness supplied.
    Missing,
}

fn build_env(cmr: Cmr, tx: &Tx) -> Env {
    let inputs: Vec<elements::TxIn> = tx
        .sequences
        .iter()
        .map(|&s| elements::TxIn {
            sequence: elements::Sequence(s),
            ..Default::default()
        })
        .collect();
    let utxos: Vec<ElementsUtxo> = tx
        .sequences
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
            value: confidential::Value::Explicit(tx.output_value),
            ..Default::default()
        }],
    };
    let mut control = vec![0xbe];
    control.extend(
        hex_decode("50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0"),
    );
    ElementsEnv::new(
        Arc::new(transaction),
        utxos,
        0,
        cmr,
        elements::taproot::ControlBlock::from_slice(&control).unwrap(),
        None,
        elements::BlockHash::all_zeros(),
    )
}

fn hex_decode(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

/// Test key `n` (1-based): secret scalar n. Key 1 is the generator, whose
/// x-only encoding is the fixed key A.
fn keypair(n: u8) -> secp256k1::Keypair {
    let secp = secp256k1::Secp256k1::new();
    let mut bytes = [0u8; 32];
    bytes[31] = n;
    let secret = secp256k1::SecretKey::from_slice(&bytes).unwrap();
    secp256k1::Keypair::from_secret_key(&secp, &secret)
}

/// Runs a probe program in `env` and returns the display of its u256 output.
fn probe(source: &str, env: &Env) -> String {
    let template = TemplateProgram::new_with_unstable(
        source,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .expect("probe compiles");
    let program = template
        .instantiate(Arguments::default(), false)
        .expect("probe instantiates");
    let satisfied = program
        .satisfy(WitnessValues::default())
        .expect("probe satisfies");
    let redeem = satisfied.redeem().prune(env).expect("probe prunes");
    let mut machine = BitMachine::for_program(&redeem).expect("probe machine");
    let output: Value = machine.exec(&redeem, env).expect("probe executes");
    format!("{output}")
}

fn parse32(text: &str) -> [u8; 32] {
    let digits = text.trim().trim_start_matches("0x");
    assert_eq!(digits.len(), 64, "unexpected u256 display: {text}");
    let bytes = hex_decode(digits);
    bytes.try_into().unwrap()
}

/// H(G || G || BE32(V) || BE32(L) || E || input_hash(0) || input_utxo_hash(0)
///   || outputs_hash || issuances_hash || output_surjection_proofs_hash)
fn custom_digest(env: &Env, tx: &Tx) -> [u8; 32] {
    let genesis = parse32(&probe(PROBE_GENESIS, env));
    let tap_env = parse32(&probe(PROBE_TAP_ENV, env));
    let input_hash = parse32(&probe(PROBE_INPUT_HASH, env));
    let input_utxo_hash = parse32(&probe(PROBE_INPUT_UTXO_HASH, env));
    let outputs_hash = parse32(&probe(PROBE_OUTPUTS_HASH, env));
    let issuances_hash = parse32(&probe(PROBE_ISSUANCES_HASH, env));
    let surjection_hash = parse32(&probe(PROBE_SURJECTION_HASH, env));
    let mut preimage = Vec::with_capacity(264);
    preimage.extend_from_slice(&genesis);
    preimage.extend_from_slice(&genesis);
    preimage.extend_from_slice(&tx.version.to_be_bytes());
    preimage.extend_from_slice(&tx.locktime.to_be_bytes());
    preimage.extend_from_slice(&tap_env);
    preimage.extend_from_slice(&input_hash);
    preimage.extend_from_slice(&input_utxo_hash);
    preimage.extend_from_slice(&outputs_hash);
    preimage.extend_from_slice(&issuances_hash);
    preimage.extend_from_slice(&surjection_hash);
    assert_eq!(preimage.len(), 264);
    sha256::Hash::hash(&preimage).to_byte_array()
}

fn cmr_of(source: &str) -> Cmr {
    TemplateProgram::new_with_unstable(
        source,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .expect("other program compiles")
    .instantiate(Arguments::default(), false)
    .expect("other program instantiates")
    .commit()
    .cmr()
}

/// Signs with `sign_tx` (optionally for a different executing leaf) and then
/// executes the contract against `exec_tx`. Errors are prefixed by stage.
fn run(
    sign_tx: &Tx,
    exec_tx: &Tx,
    key: u8,
    kind: Kind,
    sign_leaf: Option<Cmr>,
) -> Result<(), String> {
    let template = TemplateProgram::new_with_unstable(
        CONTRACT,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| format!("compilation: {e}"))?;
    let program = template
        .instantiate(Arguments::default(), false)
        .map_err(|e| format!("arguments: {e}"))?;
    let cmr = program.commit().cmr();

    let sign_env = build_env(sign_leaf.unwrap_or(cmr), sign_tx);
    let signature = match kind {
        Kind::Missing => None,
        Kind::Invalid => Some(format!("0x{}", "00".repeat(64))),
        Kind::Custom | Kind::SighashAll => {
            let digest = if kind == Kind::Custom {
                custom_digest(&sign_env, sign_tx)
            } else {
                sign_env.c_tx_env().sighash_all().to_byte_array()
            };
            let message = secp256k1::Message::from_digest(digest);
            let secp = secp256k1::Secp256k1::new();
            Some(format!(
                "0x{}",
                secp.sign_schnorr_no_aux_rand(&message, &keypair(key))
            ))
        }
    };

    let mut witnesses = HashMap::new();
    if let Some(text) = &signature {
        for (name, ty) in template.witness_types().iter() {
            if name.as_ref() == "SIG" {
                let value = Value::parse_from_str(text, ty)
                    .map_err(|e| format!("witness-parsing: {e}"))?;
                witnesses.insert(name.clone(), value);
            }
        }
    }
    let satisfied = program
        .satisfy(WitnessValues::from(witnesses))
        .map_err(|e| format!("satisfaction: {e}"))?;
    let exec_env = build_env(cmr, exec_tx);
    let redeem = satisfied
        .redeem()
        .prune(&exec_env)
        .map_err(|e| format!("execution: {e}"))?;
    let mut machine =
        BitMachine::for_program(&redeem).map_err(|e| format!("execution: {e}"))?;
    machine
        .exec(&redeem, &exec_env)
        .map_err(|e| format!("execution: {e}"))?;
    Ok(())
}

fn accepts(sign_tx: &Tx, exec_tx: &Tx, key: u8, kind: Kind) {
    if let Err(error) = run(sign_tx, exec_tx, key, kind, None) {
        panic!("expected acceptance for {exec_tx:?}, got: {error}");
    }
}

fn rejects(sign_tx: &Tx, exec_tx: &Tx, key: u8, kind: Kind, stage: &str) {
    match run(sign_tx, exec_tx, key, kind, None) {
        Ok(()) => panic!("expected rejection for {exec_tx:?} ({kind:?})"),
        Err(error) => assert!(
            error.starts_with(stage),
            "expected {stage} failure, got: {error}"
        ),
    }
}

#[test]
fn accepts_key_a_signature_over_custom_digest() {
    let tx = Tx::default();
    accepts(&tx, &tx, 1, Kind::Custom);
}

#[test]
fn accepts_nondefault_version_locktime_and_final_sequence() {
    let v3 = Tx {
        version: 3,
        locktime: 500_000_001,
        ..Tx::default()
    };
    accepts(&v3, &v3, 1, Kind::Custom);
    let finals = Tx {
        sequences: vec![0xffffffff],
        ..Tx::default()
    };
    accepts(&finals, &finals, 1, Kind::Custom);
}

#[test]
fn accepts_two_input_transaction_signed_with_both_inputs() {
    let tx = Tx {
        sequences: vec![0xfffffffe, 0xffffffff],
        ..Tx::default()
    };
    accepts(&tx, &tx, 1, Kind::Custom);
}

#[test]
fn rejects_sighash_all_signature_over_wrong_message() {
    let tx = Tx::default();
    rejects(&tx, &tx, 1, Kind::SighashAll, "execution");
}

#[test]
fn rejects_signature_from_other_key() {
    let tx = Tx::default();
    // Secret 2 (not key A).
    rejects(&tx, &tx, 2, Kind::Custom, "execution");
}

#[test]
fn rejects_all_zero_signature() {
    let tx = Tx::default();
    rejects(&tx, &tx, 1, Kind::Invalid, "execution");
}

#[test]
fn rejects_missing_signature_witness() {
    let tx = Tx::default();
    rejects(&tx, &tx, 1, Kind::Missing, "satisfaction");
}

#[test]
fn rejects_output_value_changed_after_signing() {
    let signed = Tx::default();
    let altered = Tx {
        output_value: 99_998,
        ..Tx::default()
    };
    rejects(&signed, &altered, 1, Kind::Custom, "execution");
}

#[test]
fn rejects_locktime_changed_after_signing() {
    let signed = Tx::default();
    let altered = Tx {
        locktime: 1,
        ..Tx::default()
    };
    rejects(&signed, &altered, 1, Kind::Custom, "execution");
}

#[test]
fn rejects_version_changed_after_signing() {
    let signed = Tx::default();
    let altered = Tx {
        version: 3,
        ..Tx::default()
    };
    rejects(&signed, &altered, 1, Kind::Custom, "execution");
}

#[test]
fn rejects_sequence_changed_after_signing() {
    let signed = Tx::default();
    let altered = Tx {
        sequences: vec![0xffffffff],
        ..Tx::default()
    };
    rejects(&signed, &altered, 1, Kind::Custom, "execution");
}

/// Documents the stated caveat: adding an ordinary second input changes
/// issuances_hash (absence markers for all inputs), so the signature fails.
#[test]
fn rejects_added_ordinary_input_after_signing() {
    let signed = Tx::default();
    let with_extra = Tx {
        sequences: vec![0xfffffffe, 0xfffffffe],
        ..Tx::default()
    };
    rejects(&signed, &with_extra, 1, Kind::Custom, "execution");
}

#[test]
fn rejects_signature_bound_to_other_executing_leaf() {
    let tx = Tx::default();
    let other = cmr_of("fn main() { assert!(jet::eq_8(1, 1)); }");
    match run(&tx, &tx, 1, Kind::Custom, Some(other)) {
        Ok(()) => panic!("expected rejection: signature bound to a different leaf CMR"),
        Err(error) => assert!(error.starts_with("execution"), "got: {error}"),
    }
}
