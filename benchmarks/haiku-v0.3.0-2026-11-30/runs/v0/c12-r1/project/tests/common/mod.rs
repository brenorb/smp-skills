//! Offline Elements execution harness for the simplicityhl 0.9 / smplx-std 0.3 API.
//!
//! Adapted from the bundled skill fixture (`contract_test_fixture.rs`): the fixture's
//! `TemplateProgram`/`instantiate`/`witness_types` calls do not exist in this toolchain,
//! so compilation goes through `CompiledProgram::new`. The transaction environment
//! (one configurable Elements transaction, empty scripts, explicit asset/value) is kept.
//! This file contains no contract-specific policy expectations.
#![allow(dead_code)]
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{BitMachine, Value as SimValue};
use simplex::simplicityhl::{Arguments, CompiledProgram, WitnessValues};
use std::sync::Arc;

/// Spending-transaction description. Defaults give one input (sequence non-final), one output.
#[derive(Clone, Debug)]
pub struct Tx {
    pub version: u32,
    pub locktime: u32,
    /// One entry per input: (sequence, scriptSig bytes).
    pub inputs: Vec<(u32, Vec<u8>)>,
    /// One entry per output: explicit value in sats; asset is fixed.
    pub outputs: Vec<u64>,
    /// The executing input index (`i`).
    pub index: u32,
}

impl Default for Tx {
    fn default() -> Self {
        Self {
            version: 2,
            locktime: 0,
            inputs: vec![(0xffff_fffe, Vec::new())],
            outputs: vec![99_999],
            index: 0,
        }
    }
}

#[derive(Debug)]
pub struct Failure {
    pub stage: &'static str,
    pub message: String,
}

const ASSET: [u8; 32] = [1; 32];

fn environment(cmr: simplex::simplicityhl::simplicity::Cmr, tx: &Tx) -> ElementsEnv<Arc<elements::Transaction>> {
    let inputs: Vec<elements::TxIn> = tx
        .inputs
        .iter()
        .map(|(sequence, script)| elements::TxIn {
            sequence: elements::Sequence(*sequence),
            script_sig: elements::Script::from(script.clone()),
            ..Default::default()
        })
        .collect();
    let utxos = tx
        .inputs
        .iter()
        .map(|_| ElementsUtxo {
            script_pubkey: elements::Script::new(),
            asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array(ASSET)),
            value: confidential::Value::Explicit(100_000),
        })
        .collect();
    let outputs = tx
        .outputs
        .iter()
        .map(|value| elements::TxOut {
            asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array(ASSET)),
            value: confidential::Value::Explicit(*value),
            ..Default::default()
        })
        .collect();
    let transaction = elements::Transaction {
        version: tx.version,
        lock_time: elements::LockTime::from_consensus(tx.locktime),
        input: inputs,
        output: outputs,
    };
    let mut ctrl = vec![0xbe];
    ctrl.extend(
        hex::decode("50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0").unwrap(),
    );
    ElementsEnv::new(
        Arc::new(transaction),
        utxos,
        tx.index,
        cmr,
        elements::taproot::ControlBlock::from_slice(&ctrl).unwrap(),
        None,
        elements::BlockHash::from_byte_array([0; 32]),
    )
}

/// Compile `source` (no parameters, no witnesses), run it in the environment of `tx`,
/// and return the program's output value. `Ok` means the program accepted.
pub fn run(source: &str, tx: &Tx) -> Result<SimValue, Failure> {
    let compiled = CompiledProgram::new(
        source.to_string(),
        Arguments::default(),
        false,
        Box::new(ElementsJetHinter),
    )
    .map_err(|message| Failure { stage: "compilation", message })?;
    let satisfied = compiled
        .satisfy(WitnessValues::default())
        .map_err(|message| Failure { stage: "satisfaction", message: message.to_string() })?;
    let cmr = compiled.commit().cmr();
    let env = environment(cmr, tx);
    let redeem = satisfied
        .redeem()
        .prune(&env)
        .map_err(|e| Failure { stage: "execution", message: e.to_string() })?;
    let mut machine = BitMachine::for_program(&redeem)
        .map_err(|e| Failure { stage: "execution", message: e.to_string() })?;
    machine
        .exec(&redeem, &env)
        .map_err(|e| Failure { stage: "execution", message: e.to_string() })
}

/// Accept/reject view: `Ok(())` when the program executes successfully.
pub fn evaluate(source: &str, tx: &Tx) -> Result<(), Failure> {
    run(source, tx).map(|_| ())
}
