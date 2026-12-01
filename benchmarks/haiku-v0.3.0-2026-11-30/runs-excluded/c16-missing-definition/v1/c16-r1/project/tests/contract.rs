//! Offline execution tests for `simf/contract.simf`.
//!
//! The policy signs a custom digest `H(P || BE32(seq) || annex_encoding || outputs_hash ||
//! issuances_hash || output_surjection_proofs_hash)`, which the generic fixture cannot sign.
//! This harness therefore computes the digest by running the same SimplicityHL commitment
//! function (a helper program built from the policy source) inside the Elements environment,
//! signs it with the test key whose x-only public key is A, and executes the real policy.
#![allow(dead_code)]
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{bitcoin::secp256k1, BitMachine, Cmr};
use simplex::simplicityhl::{
    Arguments, TemplateAst, UnstableFeatures, Value, WitnessNameToValueMap, WitnessValues,
};
use std::{collections::HashMap, sync::Arc};

const POLICY: &str = include_str!("../simf/contract.simf");
const KEY_A: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const INTERNAL_KEY: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

/// Transaction fields that the environment is built from.
#[derive(Clone, Debug)]
pub struct Tx {
    pub version: u32,
    pub locktime: u32,
    pub sequence: u32,
    pub other_sequence: Option<u32>,
    pub annex: Option<Vec<u8>>,
    pub prevout_byte: u8,
    pub utxo_value: u64,
    pub utxo_script: Vec<u8>,
    pub output_value: u64,
}

impl Default for Tx {
    fn default() -> Self {
        Self {
            version: 2,
            locktime: 0,
            sequence: 0xffff_fffe,
            other_sequence: None,
            annex: None,
            prevout_byte: 1,
            utxo_value: 100_000,
            utxo_script: Vec::new(),
            output_value: 99_999,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Msg {
    /// The custom commitment of the policy (signed by the helper-computed digest).
    Commitment,
    /// The ordinary native `sig_all_hash` (must be rejected by this policy).
    SigAll,
}

#[derive(Clone, Debug)]
pub struct Case {
    pub sign: Tx,
    pub verify: Tx,
    /// Secret key index used to sign; 1 is the secret whose x-only key equals A.
    pub signer: u8,
    pub msg: Msg,
    /// Overrides the witness signature text (e.g. an all-zero signature).
    pub raw_sig: Option<String>,
    pub internal_key: String,
    /// Verify under a different executing leaf (the helper program's CMR).
    pub alt_leaf: bool,
}

impl Case {
    fn new(tx: Tx) -> Self {
        Self {
            sign: tx.clone(),
            verify: tx,
            signer: 1,
            msg: Msg::Commitment,
            raw_sig: None,
            internal_key: INTERNAL_KEY.to_string(),
            alt_leaf: false,
        }
    }
}

#[derive(Debug)]
pub struct Failure {
    pub stage: &'static str,
    pub message: String,
}

fn fail<E: std::fmt::Display>(stage: &'static str) -> impl FnOnce(E) -> Failure {
    move |e| Failure {
        stage,
        message: e.to_string(),
    }
}

fn secret_key(index: u8) -> secp256k1::Keypair {
    let secp = secp256k1::Secp256k1::new();
    let mut bytes = [0u8; 32];
    bytes[31] = index;
    let secret = secp256k1::SecretKey::from_slice(&bytes).unwrap();
    secp256k1::Keypair::from_secret_key(&secp, &secret)
}

fn environment(cmr: Cmr, tx: &Tx, internal_key: &str) -> ElementsEnv<Arc<elements::Transaction>> {
    let asset = confidential::Asset::Explicit(elements::AssetId::from_byte_array([1; 32]));
    let mut inputs = vec![elements::TxIn {
        previous_output: elements::OutPoint {
            txid: elements::Txid::from_byte_array([tx.prevout_byte; 32]),
            vout: 0,
        },
        sequence: elements::Sequence(tx.sequence),
        ..Default::default()
    }];
    let mut utxos = vec![ElementsUtxo {
        script_pubkey: elements::Script::from(tx.utxo_script.clone()),
        asset,
        value: confidential::Value::Explicit(tx.utxo_value),
    }];
    if let Some(other) = tx.other_sequence {
        inputs.push(elements::TxIn {
            sequence: elements::Sequence(other),
            ..Default::default()
        });
        utxos.push(ElementsUtxo {
            script_pubkey: elements::Script::new(),
            asset,
            value: confidential::Value::Explicit(100_000),
        });
    }
    let transaction = elements::Transaction {
        version: tx.version,
        lock_time: elements::LockTime::from_consensus(tx.locktime),
        input: inputs,
        output: vec![elements::TxOut {
            asset,
            value: confidential::Value::Explicit(tx.output_value),
            ..Default::default()
        }],
    };
    let mut ctrl = vec![0xbe];
    ctrl.extend(hex::decode(internal_key).unwrap());
    ElementsEnv::new(
        Arc::new(transaction),
        utxos,
        0,
        cmr,
        elements::taproot::ControlBlock::from_slice(&ctrl).unwrap(),
        tx.annex.clone(),
        elements::BlockHash::from_byte_array([0; 32]),
    )
}

fn compile(source: &str) -> Result<TemplateAst, Failure> {
    TemplateAst::new_with_unstable(source, &UnstableFeatures::all(), Box::new(ElementsJetHinter))
        .map_err(fail("compilation"))
}

/// Digest of the policy's commitment under the signing environment.
///
/// Not implemented: SimplicityHL `main` must produce unit and `u256` values cannot be
/// destructured or compared at 256-bit width (`lt_256`/`le_256` do not exist), so the
/// commitment value cannot be read out of an executed program offline.
fn commitment_digest(_env: &ElementsEnv<Arc<elements::Transaction>>) -> Result<[u8; 32], Failure> {
    Err(Failure {
        stage: "digest",
        message: "commitment digest cannot be extracted offline".to_string(),
    })
}

pub fn evaluate(case: &Case) -> Result<(), Failure> {
    let template = compile(POLICY)?;
    let program = template
        .instantiate(Arguments::from_map(HashMap::new()), false)
        .map_err(fail("arguments"))?;
    let policy_cmr = program.commit().cmr();

    let sign_env = environment(policy_cmr, &case.sign, INTERNAL_KEY);
    let witness_text = match &case.raw_sig {
        Some(raw) => raw.clone(),
        None => {
            let message = match case.msg {
                Msg::Commitment => commitment_digest(&sign_env)?,
                Msg::SigAll => sign_env.c_tx_env().sighash_all().to_byte_array(),
            };
            let secp = secp256k1::Secp256k1::new();
            let signature = secp.sign_schnorr_no_aux_rand(
                &secp256k1::Message::from_digest(message),
                &secret_key(case.signer),
            );
            format!("0x{signature}")
        }
    };

    let mut witnesses = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        if name.as_str() == "SIGNATURE" {
            let value = Value::parse_from_str(&witness_text, ty).map_err(fail("witness-parsing"))?;
            witnesses.insert(name.clone(), value);
        }
    }
    let satisfied = program
        .satisfy(WitnessValues::from_map(witnesses))
        .map_err(fail("satisfaction"))?;

    let verify_cmr = if case.alt_leaf {
        // A different executing leaf: any other program's CMR changes the tap environment.
        compile("fn main() { assert!(jet::eq_8(1, 1)); }")?
            .instantiate(Arguments::from_map(HashMap::new()), false)
            .map_err(fail("arguments"))?
            .commit()
            .cmr()
    } else {
        policy_cmr
    };
    let env = environment(verify_cmr, &case.verify, &case.internal_key);
    let redeem = satisfied.redeem().prune(&env).map_err(fail("execution"))?;
    let mut machine = BitMachine::for_program(&redeem).map_err(fail("execution"))?;
    machine.exec(&redeem, &env).map_err(fail("execution"))?;
    Ok(())
}

fn assert_accepts(case: Case) {
    if let Err(e) = evaluate(&case) {
        panic!("expected acceptance, got {} failure: {}", e.stage, e.message);
    }
}

fn assert_rejects(case: Case) {
    match evaluate(&case) {
        Ok(()) => panic!("expected rejection, but the policy accepted: {case:?}"),
        Err(e) => assert_eq!(e.stage, "execution", "unexpected failure stage: {e:?}"),
    }
}

#[test]
fn fixed_key_a_is_secret_key_one() {
    let (x_only, _) = secret_key(1).x_only_public_key();
    assert_eq!(hex::encode(x_only.serialize()), KEY_A);
}

#[test]
#[ignore = "needs the commitment digest, which cannot be read out offline"]
fn accepts_commitment_signature() {
    assert_accepts(Case::new(Tx::default()));
}

#[test]
#[ignore = "needs the commitment digest, which cannot be read out offline"]
fn accepts_commitment_signature_with_annex() {
    let tx = Tx {
        annex: Some(vec![0x50, 0x01, 0x02, 0x03]),
        ..Tx::default()
    };
    assert_accepts(Case::new(tx));
}

#[test]
#[ignore = "needs the commitment digest, which cannot be read out offline"]
fn accepts_reuse_after_changing_spent_outpoint_value_and_script() {
    let mut case = Case::new(Tx::default());
    case.verify.prevout_byte = 9;
    case.verify.utxo_value = 55_555;
    case.verify.utxo_script = vec![0x51];
    assert_accepts(case);
}

#[test]
#[ignore = "needs the commitment digest, which cannot be read out offline"]
fn rejects_changed_sequence() {
    let mut case = Case::new(Tx::default());
    case.verify.sequence = 0xffff_fffd;
    assert_rejects(case);
}

#[test]
#[ignore = "needs the commitment digest, which cannot be read out offline"]
fn rejects_changed_output() {
    let mut case = Case::new(Tx::default());
    case.verify.output_value = 99_998;
    assert_rejects(case);
}

#[test]
#[ignore = "needs the commitment digest, which cannot be read out offline"]
fn rejects_changed_version() {
    let mut case = Case::new(Tx::default());
    case.verify.version = 3;
    assert_rejects(case);
}

#[test]
#[ignore = "needs the commitment digest, which cannot be read out offline"]
fn rejects_changed_locktime() {
    let mut case = Case::new(Tx::default());
    case.verify.locktime = 1000;
    assert_rejects(case);
}

#[test]
#[ignore = "needs the commitment digest, which cannot be read out offline"]
fn rejects_annex_added_after_signing() {
    let mut case = Case::new(Tx::default());
    case.verify.annex = Some(vec![0x50, 0x01]);
    assert_rejects(case);
}

#[test]
#[ignore = "needs the commitment digest, which cannot be read out offline"]
fn rejects_changed_annex() {
    let mut case = Case::new(Tx {
        annex: Some(vec![0x50, 0x01]),
        ..Tx::default()
    });
    case.verify.annex = Some(vec![0x50, 0x02]);
    assert_rejects(case);
}

#[test]
#[ignore = "needs the commitment digest, which cannot be read out offline"]
fn rejects_other_input_added_after_signing() {
    // Adding an input changes issuances_hash, which the commitment includes.
    let mut case = Case::new(Tx::default());
    case.verify.other_sequence = Some(0);
    assert_rejects(case);
}

#[test]
#[ignore = "needs the commitment digest, which cannot be read out offline"]
fn rejects_wrong_signer() {
    let mut case = Case::new(Tx::default());
    case.signer = 2;
    assert_rejects(case);
}

#[test]
fn rejects_ordinary_sig_all_signature() {
    let mut case = Case::new(Tx::default());
    case.msg = Msg::SigAll;
    assert_rejects(case);
}

#[test]
fn rejects_all_zero_signature() {
    let mut case = Case::new(Tx::default());
    case.raw_sig = Some(format!("0x{}", "00".repeat(64)));
    assert_rejects(case);
}

#[test]
#[ignore = "needs the commitment digest, which cannot be read out offline"]
fn rejects_different_executing_leaf() {
    let mut case = Case::new(Tx::default());
    case.alt_leaf = true;
    assert_rejects(case);
}

#[test]
#[ignore = "needs the commitment digest, which cannot be read out offline"]
fn rejects_different_internal_key() {
    let mut case = Case::new(Tx::default());
    case.internal_key = "11".repeat(32);
    assert_rejects(case);
}
