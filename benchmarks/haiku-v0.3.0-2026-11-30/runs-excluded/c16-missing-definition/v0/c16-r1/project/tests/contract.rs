//! Offline checks for simf/contract.simf (key A, reduced current-input commitment).
//!
//! Limitations (see final report):
//! - No positive (acceptance) execution test: a valid signature needs the native
//!   outputs_hash / issuances_hash / output_surjection_proofs_hash values, which this
//!   Simplex 0.3.0 offline harness did not expose to Rust.
//! - Witness-value construction for signatures did not compile against the
//!   simplicityhl 0.9 API in this environment, so only the no-witness path runs.

use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{BitMachine, Cmr};
use simplex::simplicityhl::{Arguments, CompiledProgram, WitnessValues};
use std::sync::Arc;

const SOURCE: &str = include_str!("../simf/contract.simf");
/// Placeholder deployment prefix P for tests only; the C15 value was not available.
const TEST_PREFIX: &str = "0x0000000000000000000000000000000000000000000000000000000000000001";

fn environment(cmr: Cmr, sequence: u32) -> ElementsEnv<Arc<elements::Transaction>> {
    let tx = elements::Transaction {
        version: 2,
        lock_time: elements::LockTime::from_consensus(0),
        input: vec![elements::TxIn {
            sequence: elements::Sequence(sequence),
            ..Default::default()
        }],
        output: vec![elements::TxOut {
            asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array([1; 32])),
            value: confidential::Value::Explicit(99_999),
            ..Default::default()
        }],
    };
    let utxos = vec![ElementsUtxo {
        script_pubkey: elements::Script::new(),
        asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array([1; 32])),
        value: confidential::Value::Explicit(100_000),
    }];
    let mut ctrl = vec![0xbe];
    ctrl.extend(hex::decode("50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0").unwrap());
    ElementsEnv::new(
        Arc::new(tx),
        utxos,
        0,
        cmr,
        elements::taproot::ControlBlock::from_slice(&ctrl).unwrap(),
        None,
        elements::BlockHash::from_byte_array([0; 32]),
    )
}

fn instantiate() -> CompiledProgram {
    let src = SOURCE.replace("param::PREFIX", TEST_PREFIX);
    CompiledProgram::new(src.as_str(), Arguments::default(), false, Box::new(ElementsJetHinter))
        .expect("contract must compile")
}

#[test]
fn compiles_with_key_a_literal() {
    let program = instantiate();
    assert_ne!(program.commit().cmr().to_string(), "");
}

#[test]
fn rejects_missing_signature_witness() {
    let program = instantiate();
    let env = environment(program.commit().cmr(), 0xfffffffe);
    let result = program
        .satisfy(WitnessValues::default())
        .map(|satisfied| satisfied.redeem().prune(&env).map(|_| ()));
    assert!(
        !matches!(result, Ok(Ok(()))),
        "a spend without a signature witness must not produce an executable redeem"
    );
    let _ = BitMachine::for_program;
}
