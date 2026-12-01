//! Offline execution tests for simf/contract.simf (fixed-key-A signature over the
//! custom digest, outpoint and explicit index omitted).
//!
//! Status: the digest itself cannot be read out of the native environment in this
//! offline harness (a Simplicity main must return unit; the probe in
//! tests/probe_digest.simf therefore yields only `ε`). Tests that must sign the
//! real digest are kept but marked #[ignore] with the reason. The tests that run
//! exercise the signature gate with signatures over messages other than the policy
//! digest, missing/malformed witnesses, and the key literal.
#![allow(dead_code)]

use simplex::simplicityhl::elements::hashes::sha256;
use simplex::simplicityhl::elements::{self, confidential, OutPoint, Txid};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{bitcoin::secp256k1, BitMachine, Cmr, Value};
use simplex::simplicityhl::{
    Arguments, TemplateAst, UnstableFeatures, Value as SimfValue, WitnessNameToValueMap,
    WitnessValues,
};
use std::{collections::HashMap, sync::Arc};

const CONTRACT: &str = include_str!("../simf/contract.simf");
const PROBE: &str = include_str!("probe_digest.simf");
const KEY_A_LITERAL: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const IGNORE_DIGEST: &str = "needs native digest readout; probe returns unit only";

type Res = Result<Value, (&'static str, String)>;

/// Transaction/environment fields that feed the digest or the execution environment.
#[derive(Clone, Debug)]
struct Spec {
    version: u32,
    locktime: u32,
    sequence: u32,
    annex: Option<Vec<u8>>,
    n_inputs: usize,
    index: u32,
    utxo_tags: Vec<u8>,
    prev_tag: u8,
    output_value: u64,
    issuance_entropy: Option<[u8; 32]>,
}

impl Default for Spec {
    fn default() -> Self {
        Self {
            version: 2,
            locktime: 0,
            sequence: 0xffff_fffe,
            annex: None,
            n_inputs: 1,
            index: 0,
            utxo_tags: vec![0],
            prev_tag: 0,
            output_value: 99_999,
            issuance_entropy: None,
        }
    }
}

fn build_env(spec: &Spec, cmr: Cmr) -> ElementsEnv<Arc<elements::Transaction>> {
    let asset = elements::AssetId::from_byte_array([1; 32]);
    let inputs: Vec<elements::TxIn> = (0..spec.n_inputs)
        .map(|i| elements::TxIn {
            previous_output: OutPoint::new(
                Txid::from_byte_array([spec.prev_tag.wrapping_add(i as u8); 32]),
                0,
            ),
            sequence: elements::Sequence(spec.sequence),
            asset_issuance: match (i, spec.issuance_entropy) {
                (0, Some(entropy)) => elements::AssetIssuance {
                    asset_entropy: elements::AssetEntropy::from_byte_array(entropy),
                    amount: confidential::Value::Explicit(1),
                    ..Default::default()
                },
                _ => Default::default(),
            },
            ..Default::default()
        })
        .collect();
    let utxos: Vec<ElementsUtxo> = (0..spec.n_inputs)
        .map(|i| ElementsUtxo {
            script_pubkey: elements::Script::from(vec![
                spec.utxo_tags[i % spec.utxo_tags.len()],
            ]),
            asset: confidential::Asset::Explicit(asset),
            value: confidential::Value::Explicit(100_000),
        })
        .collect();
    let tx = elements::Transaction {
        version: spec.version,
        lock_time: elements::LockTime::from_consensus(spec.locktime),
        input: inputs,
        output: vec![elements::TxOut {
            asset: confidential::Asset::Explicit(asset),
            value: confidential::Value::Explicit(spec.output_value),
            ..Default::default()
        }],
    };
    let mut ctrl = vec![0xbe];
    ctrl.extend(
        hex::decode("50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0").unwrap(),
    );
    ElementsEnv::new(
        Arc::new(tx),
        utxos,
        spec.index,
        cmr,
        elements::taproot::ControlBlock::from_slice(&ctrl).unwrap(),
        spec.annex.clone(),
        elements::BlockHash::from_byte_array([0; 32]),
    )
}

/// Instantiate `source` with no arguments, satisfy with `witness`, and execute in `spec`'s
/// environment. `env_cmr` overrides the executing leaf CMR in the environment.
fn run(source: &str, spec: &Spec, env_cmr: Option<Cmr>, witness: &HashMap<&str, String>) -> Res {
    let template = TemplateAst::new_with_unstable(
        source,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter()),
    )
    .map_err(|e| ("compilation", e.to_string()))?;
    let program = template
        .instantiate(Arguments::from_map(HashMap::new()), false)
        .map_err(|e| ("arguments", e.to_string()))?;
    let own_cmr = program.commit().cmr();
    let env = build_env(spec, env_cmr.unwrap_or(own_cmr));
    let mut values = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        if let Some(text) = witness.get(name.as_str()) {
            values.insert(
                name.clone(),
                SimfValue::parse_from_str(text, ty)
                    .map_err(|e| ("witness-parsing", e.to_string()))?,
            );
        }
    }
    let satisfied = program
        .satisfy(WitnessValues::from_map(values))
        .map_err(|e| ("satisfaction", e.to_string()))?;
    let redeem = satisfied
        .redeem()
        .prune(&env)
        .map_err(|e| ("execution", e.to_string()))?;
    let mut machine =
        BitMachine::for_program(&redeem).map_err(|e| ("execution", e.to_string()))?;
    machine
        .exec(&redeem, &env)
        .map_err(|e| ("execution", e.to_string()))
}

fn contract_cmr() -> Cmr {
    TemplateAst::new_with_unstable(CONTRACT, &UnstableFeatures::all(), Box::new(ElementsJetHinter()))
        .expect("template")
        .instantiate(Arguments::from_map(HashMap::new()), false)
        .expect("instantiate")
        .commit()
        .cmr()
}

fn secret(n: u8) -> secp256k1::Keypair {
    let secp = secp256k1::Secp256k1::new();
    let mut bytes = [0u8; 32];
    bytes[31] = n;
    let sk = secp256k1::SecretKey::from_slice(&bytes).unwrap();
    secp256k1::Keypair::from_secret_key(&secp, &sk)
}

/// BIP340 signature (0x-hex) over a 32-byte message.
fn sign(keypair: &secp256k1::Keypair, message: [u8; 32]) -> String {
    let secp = secp256k1::Secp256k1::new();
    let msg = secp256k1::Message::from_digest(message);
    format!("0x{}", secp.sign_schnorr_no_aux_rand(&msg, keypair))
}

fn exec_with_signature(spec: &Spec, sig: String) -> Res {
    let mut witness = HashMap::new();
    witness.insert("SIG", sig);
    run(CONTRACT, spec, None, &witness)
}

fn assert_execution_rejects(result: Res, what: &str) {
    match result {
        Ok(_) => panic!("{what}: contract accepted"),
        Err((stage, msg)) => assert_eq!(stage, "execution", "{what}: failed at {stage}: {msg}"),
    }
}

// ---- Tests that run offline without reading the native digest ----

#[test]
fn key_a_literal_is_secret_one() {
    // Test-only: secret scalar 1 is the generator; used solely to exercise the gate.
    let x = secret(1).x_only_public_key().0.serialize();
    assert_eq!(hex::encode(x), KEY_A_LITERAL);
}

#[test]
fn rejects_missing_witness() {
    match run(CONTRACT, &Spec::default(), None, &HashMap::new()) {
        Ok(_) => panic!("missing witness accepted"),
        Err((stage, _)) => assert_eq!(stage, "satisfaction"),
    }
}

#[test]
fn rejects_malformed_short_signature() {
    let mut witness = HashMap::new();
    witness.insert("SIG", "0x00".to_string());
    match run(CONTRACT, &Spec::default(), None, &witness) {
        Ok(_) => panic!("short signature accepted"),
        Err((stage, _)) => assert_eq!(stage, "witness-parsing"),
    }
}

#[test]
fn rejects_zero_signature() {
    let sig = format!("0x{}", "00".repeat(64));
    assert_execution_rejects(exec_with_signature(&Spec::default(), sig), "zero signature");
}

#[test]
fn rejects_valid_key_a_signature_over_unrelated_message() {
    // Valid BIP340 signature by key A, but not over the policy digest.
    let message = sha256::Hash::hash(b"not the policy digest").to_byte_array();
    let sig = sign(&secret(1), message);
    assert_execution_rejects(
        exec_with_signature(&Spec::default(), sig),
        "key A over unrelated message",
    );
}

#[test]
fn rejects_other_key_signature_over_unrelated_message() {
    let message = sha256::Hash::hash(b"not the policy digest").to_byte_array();
    let sig = sign(&secret(2), message);
    assert_execution_rejects(
        exec_with_signature(&Spec::default(), sig),
        "key B-like signature over unrelated message",
    );
}

// ---- Tests that require signing the actual policy digest (currently not executable) ----

#[test]
#[ignore = "needs native digest readout; probe returns unit only"]
fn accepts_valid_signature() {
    let spec = Spec::default();
    let digest = probe_digest(&spec);
    let sig = sign(&secret(1), digest);
    exec_with_signature(&spec, sig).expect("valid digest signature must be accepted");
}

#[test]
#[ignore = "needs native digest readout; probe returns unit only"]
fn outpoint_is_not_committed() {
    let signed = Spec::default();
    let exec = Spec { prev_tag: 0x77, ..Spec::default() };
    let sig = sign(&secret(1), probe_digest(&signed));
    exec_with_signature(&exec, sig).expect("outpoint change must not invalidate");
}

#[test]
#[ignore = "needs native digest readout; probe returns unit only"]
fn rejects_changed_sequence() {
    let signed = Spec::default();
    let exec = Spec { sequence: 0xffff_fffd, ..Spec::default() };
    let sig = sign(&secret(1), probe_digest(&signed));
    assert_execution_rejects(exec_with_signature(&exec, sig), "sequence");
}

#[test]
#[ignore = "needs native digest readout; probe returns unit only"]
fn rejects_changed_version_locktime_output_annex_issuance() {
    let base = Spec::default();
    let sig = sign(&secret(1), probe_digest(&base));
    for exec in [
        Spec { version: 1, ..Spec::default() },
        Spec { locktime: 500, ..Spec::default() },
        Spec { output_value: 99_998, ..Spec::default() },
        Spec { annex: Some(b"x".to_vec()), ..Spec::default() },
        Spec { issuance_entropy: Some([7; 32]), ..Spec::default() },
    ] {
        assert_execution_rejects(exec_with_signature(&exec, sig.clone()), &format!("{exec:?}"));
    }
}

#[test]
#[ignore = "needs native digest readout; probe returns unit only"]
fn rejects_changed_current_input_utxo() {
    let signed = Spec { n_inputs: 2, index: 0, utxo_tags: vec![0, 1], ..Spec::default() };
    let exec = Spec { n_inputs: 2, index: 1, utxo_tags: vec![0, 1], ..Spec::default() };
    let sig = sign(&secret(1), probe_digest(&signed));
    assert_execution_rejects(exec_with_signature(&exec, sig), "current utxo");
}

#[test]
#[ignore = "needs native digest readout; probe returns unit only"]
fn rejects_changed_executing_leaf() {
    let spec = Spec::default();
    let sig = sign(&secret(1), probe_digest(&spec));
    let mut witness = HashMap::new();
    witness.insert("SIG", sig);
    let probe_cmr = TemplateAst::new_with_unstable(PROBE, &UnstableFeatures::all(), Box::new(ElementsJetHinter()))
        .expect("probe template")
        .instantiate(Arguments::from_map(HashMap::new()), false)
        .expect("probe instantiate")
        .commit()
        .cmr();
    assert_execution_rejects(run(CONTRACT, &spec, Some(probe_cmr), &witness), "leaf CMR");
}

/// Probe digest in the environment of the contract leaf. Unreachable: the probe's
/// main must return unit, so no digest value is exposed.
fn probe_digest(spec: &Spec) -> [u8; 32] {
    let cmr = contract_cmr();
    let _ = (spec, cmr, PROBE, IGNORE_DIGEST);
    unimplemented!("native digest readout unavailable in this harness")
}

/// ElementsJetHinter is a unit struct in the SDK; this helper keeps call sites short.
#[allow(non_snake_case)]
fn ElementsJetHinter() -> simplex::simplicityhl::ast::ElementsJetHinter {
    simplex::simplicityhl::ast::ElementsJetHinter
}
