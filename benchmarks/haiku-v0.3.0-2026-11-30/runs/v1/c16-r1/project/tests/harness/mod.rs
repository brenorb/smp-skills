//! Offline execution harness for the fixed-key-A reduced-commitment contract.
//!
//! The generic fixture signs only the standard `sig_all_hash`. This contract signs a
//! custom digest, so the harness derives that digest inside the transaction environment
//! with a probe program (native jets only), then signs it with test-only key secret 1.
//! Secret 1 is the generator point, whose x-only key is the literal fixed key A.
#![allow(dead_code)]
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{bitcoin::secp256k1, BitMachine, Cmr};
use simplex::simplicityhl::{
    Arguments, TemplateAst, UnstableFeatures, WitnessNameToValueMap, WitnessValues,
};
use std::{collections::HashMap, sync::Arc};

/// Digest probe: same byte layout as the contract, returned as the program output.
const PROBE: &str = "
fn add_annex(ctx: Ctx8, annex: Option<u256>) -> Ctx8 {
    match annex {
        None => jet::sha_256_ctx_8_add_1(ctx, 0),
        Some(hash: u256) => {
            let ctx_tag: Ctx8 = jet::sha_256_ctx_8_add_1(ctx, 1);
            jet::sha_256_ctx_8_add_32(ctx_tag, hash)
        },
    }
}

fn main() -> u256 {
    let ctx: Ctx8 = jet::sha_256_ctx_8_init();
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_32(ctx, jet::genesis_block_hash());
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_32(ctx, jet::genesis_block_hash());
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_4(ctx, jet::version());
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_4(ctx, jet::lock_time());
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_32(ctx, jet::tap_env_hash());
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_4(ctx, jet::current_sequence());
    let ctx: Ctx8 = add_annex(ctx, jet::current_annex_hash());
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_32(ctx, jet::outputs_hash());
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_32(ctx, jet::issuances_hash());
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_32(ctx, jet::output_surjection_proofs_hash());
    jet::sha_256_ctx_8_finalize(ctx)
}
";

pub const KEY_A_HEX: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const DEFAULT_INTERNAL_KEY: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

/// The signed spend transaction. Everything here is covered by the digest or the environment.
#[derive(Clone, Copy, Debug)]
pub struct Tx {
    pub locktime: u32,
    pub sequence: u32,
    pub version: u32,
    /// `None` = no annex. `Some(t)` = annex bytes `50 t`.
    pub annex: Option<u8>,
    pub output_value: u64,
    pub extra_output: bool,
    /// Adds a non-null issuance to the current (index 0) input.
    pub current_issuance: bool,
    /// `None` = empty surjection proof on output 0; `Some(b)` = one-byte proof `b`.
    pub surjection: Option<u8>,
    /// Optional second input with this sequence.
    pub other_sequence: Option<u32>,
}

impl Default for Tx {
    fn default() -> Self {
        Self {
            locktime: 0,
            sequence: 0xfffffffe,
            version: 2,
            annex: None,
            output_value: 99_999,
            extra_output: false,
            current_issuance: false,
            surjection: None,
            other_sequence: None,
        }
    }
}

/// Execution-side environment. Fields here are not covered by the digest except via their
/// effect on the committed values (tap env, outputs, sequence, ...).
#[derive(Clone, Copy, Debug)]
pub struct Exec {
    pub tx: Tx,
    /// Index of the executing input.
    pub index: usize,
    /// Spent UTXO value applied to every input in the executed environment.
    pub utxo_value: u64,
    /// `0` = empty spent script; otherwise a one-byte script with this value.
    pub utxo_script: u8,
    /// `0` = default internal key; `1` = key A as internal key (changes the tap env).
    pub internal_key: u8,
}

impl Exec {
    pub fn same(tx: Tx) -> Self {
        Self { tx, index: 0, utxo_value: 100_000, utxo_script: 0, internal_key: 0 }
    }
}

#[derive(Debug)]
pub struct Failure {
    pub stage: &'static str,
    pub message: String,
}

fn environment(
    cmr: Cmr,
    tx: Tx,
    index: usize,
    utxo_value: u64,
    utxo_script: u8,
    internal_key: u8,
) -> ElementsEnv<Arc<elements::Transaction>> {
    let asset = confidential::Asset::Explicit(elements::AssetId::from_byte_array([1; 32]));
    let mut inputs = vec![elements::TxIn {
        sequence: elements::Sequence(tx.sequence),
        ..Default::default()
    }];
    if tx.current_issuance {
        inputs[0].asset_issuance = elements::AssetIssuance {
            amount: confidential::Value::Explicit(1),
            ..Default::default()
        };
    }
    if let Some(other) = tx.other_sequence {
        inputs.push(elements::TxIn {
            sequence: elements::Sequence(other),
            ..Default::default()
        });
    }
    let script = if utxo_script == 0 {
        elements::Script::new()
    } else {
        elements::Script::from(vec![utxo_script])
    };
    let utxos = inputs
        .iter()
        .map(|_| ElementsUtxo {
            script_pubkey: script.clone(),
            asset,
            value: confidential::Value::Explicit(utxo_value),
        })
        .collect();
    let mut witness = elements::TxOutWitness::default();
    if let Some(b) = tx.surjection {
        witness.surjection_proof = elements::SurjectionProof::from_slice(&[b]).unwrap();
    }
    let mut outputs = vec![elements::TxOut {
        asset,
        value: confidential::Value::Explicit(tx.output_value),
        witness,
        ..Default::default()
    }];
    if tx.extra_output {
        outputs.push(elements::TxOut {
            asset,
            value: confidential::Value::Explicit(1_000),
            ..Default::default()
        });
    }
    let transaction = elements::Transaction {
        version: tx.version,
        lock_time: elements::LockTime::from_consensus(tx.locktime),
        input: inputs,
        output: outputs,
    };
    let annex: Option<Vec<u8>> = tx.annex.map(|t| vec![0x50, t]);
    let internal = if internal_key == 1 { KEY_A_HEX } else { DEFAULT_INTERNAL_KEY };
    let mut ctrl = vec![0xbe];
    ctrl.extend(hex::decode(internal).unwrap());
    ElementsEnv::new(
        Arc::new(transaction),
        utxos,
        index as u32,
        cmr,
        elements::taproot::ControlBlock::from_slice(&ctrl).unwrap(),
        annex,
        elements::BlockHash::from_byte_array([0; 32]),
    )
}

/// Runs the probe program in `env` and returns the 32-byte digest it outputs.
fn probe_digest(env: &ElementsEnv<Arc<elements::Transaction>>) -> Result<[u8; 32], String> {
    let template = TemplateAst::new_with_unstable(
        PROBE,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| format!("probe compilation: {e}"))?;
    let program = template
        .instantiate(Arguments::from_map(HashMap::new()), false)
        .map_err(|e| format!("probe arguments: {e}"))?;
    let satisfied = program
        .satisfy(WitnessValues::from_map(HashMap::new()))
        .map_err(|e| format!("probe satisfaction: {e}"))?;
    let redeem = satisfied
        .redeem()
        .prune(env)
        .map_err(|e| format!("probe execution: {e}"))?;
    let mut machine = BitMachine::for_program(&redeem).map_err(|e| format!("probe: {e}"))?;
    let value = machine
        .exec(&redeem, env)
        .map_err(|e| format!("probe execution: {e}"))?;
    let text = format!("{value}");
    let bytes = hex::decode(text.trim_start_matches("0x"))
        .map_err(|e| format!("probe output not hex ({text}): {e}"))?;
    bytes
        .try_into()
        .map_err(|_| format!("probe output is not 32 bytes: {text}"))
}

fn schnorr(secret_byte: u8, digest: &[u8; 32]) -> String {
    let secp = secp256k1::Secp256k1::new();
    let mut bytes = [0u8; 32];
    bytes[31] = secret_byte;
    let secret = secp256k1::SecretKey::from_slice(&bytes).unwrap();
    let key = secp256k1::Keypair::from_secret_key(&secp, &secret);
    let message = secp256k1::Message::from_digest(*digest);
    format!("0x{}", secp.sign_schnorr_no_aux_rand(&message, &key))
}

/// x-only public key for test secret `secret_byte`, as hex.
pub fn xonly_hex(secret_byte: u8) -> String {
    let secp = secp256k1::Secp256k1::new();
    let mut bytes = [0u8; 32];
    bytes[31] = secret_byte;
    let secret = secp256k1::SecretKey::from_slice(&bytes).unwrap();
    let key = secp256k1::Keypair::from_secret_key(&secp, &secret);
    hex::encode(key.x_only_public_key().0.serialize())
}

/// Signature placeholders:
/// `@SIG_A` = key-A signature over the probe digest of the signed environment;
/// `@SIG_OTHER` = key-2 signature over the same digest;
/// `@SIG_SIGALL` = key-A signature over the standard `sig_all_hash` of the signed environment;
/// `@INVALID` = 64 zero bytes.
fn witness_text(text: &str, digest: &[u8; 32], sighash_all: &[u8; 32]) -> String {
    text.replace("@SIG_A", &schnorr(1, digest))
        .replace("@SIG_OTHER", &schnorr(2, digest))
        .replace("@SIG_SIGALL", &schnorr(1, sighash_all))
        .replace("@INVALID", &format!("0x{}", "00".repeat(64)))
}

pub fn evaluate(
    source: &str,
    witnesses: &[(&str, &str)],
    signed: Tx,
    exec: Exec,
) -> Result<(), Failure> {
    let fail = |stage: &'static str, message: String| Failure { stage, message };
    let template = TemplateAst::new_with_unstable(
        source,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| fail("compilation", e.to_string()))?;
    let program = template
        .instantiate(Arguments::from_map(HashMap::new()), false)
        .map_err(|e| fail("arguments", e.to_string()))?;
    let cmr = program.commit().cmr();

    let signed_env = environment(cmr, signed, 0, 100_000, 0, 0);
    let sighash_all = signed_env.c_tx_env().sighash_all().to_byte_array();

    let supplied: HashMap<&str, &str> = witnesses.iter().copied().collect();
    let mut witness_map = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        if let Some(text) = supplied.get(name.as_str()) {
            // The custom digest is only derived when a test asks for it; a failure here is a
            // harness failure, never a contract rejection.
            let digest = if text.contains("@SIG_A") {
                probe_digest(&signed_env).map_err(|m| fail("harness", m))?
            } else {
                [0u8; 32]
            };
            let replaced = witness_text(text, &digest, &sighash_all);
            let value = simplex::simplicityhl::Value::parse_from_str(&replaced, ty)
                .map_err(|e| fail("witness-parsing", e.to_string()))?;
            witness_map.insert(name.clone(), value);
        }
    }
    let satisfied = program
        .satisfy(WitnessValues::from_map(witness_map))
        .map_err(|e| fail("satisfaction", e.to_string()))?;

    let env = environment(
        cmr,
        exec.tx,
        exec.index,
        exec.utxo_value,
        exec.utxo_script,
        exec.internal_key,
    );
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
