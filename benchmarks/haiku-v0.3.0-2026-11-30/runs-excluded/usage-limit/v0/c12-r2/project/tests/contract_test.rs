//! Offline execution tests for simf/contract.simf (transaction-structure commitment).
//!
//! Each case instantiates the real program, satisfies it (no witnesses), builds an
//! Elements transaction environment from an explicit `Tx` description, prunes and runs
//! the redeem node with the BitMachine. Acceptance = successful execution.
//!
//! The literal target in the source is `ae3d...1fc5d`, which no synthetic transaction is
//! expected to hash to. Positive cases therefore replace only that literal with the digest
//! the same program computes for the base transaction (obtained by a probe that returns
//! the digest instead of asserting it). The literal itself is also tested: the base
//! transaction must be rejected under the unmodified source.

use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential, hashes::Hash};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{BitMachine, Cmr};
use simplex::simplicityhl::{Arguments, TemplateProgram, UnstableFeatures, WitnessValues};
use std::{collections::HashMap, sync::Arc};

const SOURCE: &str = include_str!("../simf/contract.simf");
const TARGET: &str = "0xae3d019b30529c6044d2b3d7ee2e0ee5db51a7f05ed5db8f089cd5d455f1fc5d";
const DIGEST_ASSERT: &str =
    "assert!(jet::eq_256(digest, 0xae3d019b30529c6044d2b3d7ee2e0ee5db51a7f05ed5db8f089cd5d455f1fc5d));";

/// Explicit transaction environment description.
#[derive(Clone, Debug)]
struct Tx {
    version: u32,
    locktime: u32,
    /// One entry per input: (sequence, script_sig bytes).
    inputs: Vec<(u32, Vec<u8>)>,
    /// One explicit output value per output (all with the same explicit asset).
    output_values: Vec<u64>,
    /// Index of the executing input.
    index: u32,
}

impl Tx {
    fn base() -> Self {
        Tx {
            version: 2,
            locktime: 0,
            inputs: vec![(0xfffffffe, vec![])],
            output_values: vec![99_999],
            index: 0,
        }
    }
    fn two_inputs(index: u32) -> Self {
        Tx {
            inputs: vec![(0xfffffffe, vec![]), (0xfffffffd, vec![0xaa, 0xbb])],
            index,
            ..Tx::base()
        }
    }
}

fn asset() -> confidential::Asset {
    confidential::Asset::Explicit(elements::AssetId::from_byte_array([1; 32]))
}

fn control_block() -> elements::taproot::ControlBlock {
    // leaf version 0xbe followed by a 32-byte internal key (no merkle path).
    let mut bytes = vec![0xbe];
    bytes.extend_from_slice(&[
        0x50, 0x92, 0x9b, 0x74, 0xc1, 0xa0, 0x49, 0x54, 0xb7, 0x8b, 0x4b, 0x60, 0x35, 0xe9,
        0x7a, 0x5e, 0x07, 0x8a, 0x5a, 0x0f, 0x28, 0xec, 0x96, 0xd5, 0x47, 0xbf, 0xee, 0x9a,
        0xce, 0x80, 0x3a, 0xc0,
    ]);
    elements::taproot::ControlBlock::from_slice(&bytes).unwrap()
}

fn environment(cmr: Cmr, tx: &Tx) -> ElementsEnv<Arc<elements::Transaction>> {
    let input = tx
        .inputs
        .iter()
        .map(|(sequence, script_sig)| elements::TxIn {
            sequence: elements::Sequence(*sequence),
            script_sig: elements::Script::from(script_sig.clone()),
            ..Default::default()
        })
        .collect();
    let utxos = tx
        .inputs
        .iter()
        .map(|_| ElementsUtxo {
            script_pubkey: elements::Script::new(),
            asset: asset(),
            value: confidential::Value::Explicit(100_000),
        })
        .collect();
    let output = tx
        .output_values
        .iter()
        .map(|value| elements::TxOut {
            asset: asset(),
            value: confidential::Value::Explicit(*value),
            ..Default::default()
        })
        .collect();
    let transaction = elements::Transaction {
        version: tx.version,
        lock_time: elements::LockTime::from_consensus(tx.locktime),
        input: input,
        output: output,
    };
    ElementsEnv::new(
        Arc::new(transaction),
        utxos,
        tx.index,
        cmr,
        control_block(),
        None,
        elements::BlockHash::all_zeros(),
    )
}

/// Instantiates, satisfies, prunes and executes `source` against `tx`.
/// Returns the program's output value on success, or a stage-tagged error string.
fn run(source: &str, tx: &Tx) -> Result<String, String> {
    let template = TemplateProgram::new_with_unstable(
        source,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| format!("compilation: {e}"))?;
    let program = template
        .instantiate(Arguments::from(HashMap::new()), false)
        .map_err(|e| format!("arguments: {e}"))?;
    let satisfied = program
        .satisfy(WitnessValues::from(HashMap::new()))
        .map_err(|e| format!("satisfaction: {e}"))?;
    let env = environment(program.commit().cmr(), tx);
    let redeem = satisfied
        .redeem()
        .prune(&env)
        .map_err(|e| format!("execution: {e}"))?;
    let mut machine =
        BitMachine::for_program(&redeem).map_err(|e| format!("execution: {e}"))?;
    let output = machine
        .exec(&redeem, &env)
        .map_err(|e| format!("execution: {e}"))?;
    Ok(format!("{output:?}"))
}

/// Accepts iff execution succeeds.
fn accepts(source: &str, tx: &Tx) -> bool {
    match run(source, tx) {
        Ok(_) => true,
        Err(e) => {
            eprintln!("rejected: {e}");
            false
        }
    }
}

/// Source whose main returns the transcript digest computed by the same jets.
fn probe_source() -> String {
    SOURCE
        .replace("fn main() {", "fn main() -> u256 {")
        .replace(DIGEST_ASSERT, "digest")
}

/// Digest the contract's transcript computes for `tx`, read from the program output.
fn digest_of(tx: &Tx) -> String {
    let out = run(&probe_source(), tx).expect("probe must execute");
    let hex = out
        .split(|c: char| !c.is_ascii_hexdigit() && c != 'x')
        .find(|s| s.len() >= 64)
        .expect("probe output must contain a 32-byte hex digest")
        .to_string();
    let digits = hex.trim_start_matches("0x");
    assert_eq!(digits.len(), 64, "unexpected probe output: {out}");
    format!("0x{digits}")
}

/// Program with the literal target replaced by the digest of `tx` (test instantiation only).
fn source_for(tx: &Tx) -> String {
    SOURCE.replace(TARGET, &digest_of(tx))
}

#[test]
fn literal_target_rejects_synthetic_base_transaction() {
    let base = Tx::base();
    let digest = digest_of(&base);
    assert_ne!(digest, TARGET, "fixture transaction unexpectedly matches the literal");
    let err = run(SOURCE, &base).expect_err("literal target must reject");
    assert!(err.starts_with("execution:"), "unexpected failure stage: {err}");
}

#[test]
fn base_transaction_accepted_when_target_matches_its_digest() {
    let base = Tx::base();
    assert!(accepts(&source_for(&base), &base));
}

#[test]
fn two_input_transaction_accepted_at_its_own_index() {
    let tx = Tx::two_inputs(1);
    assert!(accepts(&source_for(&tx), &tx));
}

#[test]
fn two_outputs_transaction_accepted_under_its_digest() {
    let tx = Tx {
        output_values: vec![50_000, 49_999],
        ..Tx::base()
    };
    assert!(accepts(&source_for(&tx), &tx));
}

#[test]
fn digest_is_sensitive_to_each_committed_component() {
    let base = Tx::base();
    let base_digest = digest_of(&base);
    let variants = [
        ("version", Tx { version: 1, ..Tx::base() }),
        ("version_3", Tx { version: 3, ..Tx::base() }),
        ("locktime", Tx { locktime: 1, ..Tx::base() }),
        ("locktime_time_range", Tx { locktime: 500_000_000, ..Tx::base() }),
        ("sequence", Tx { inputs: vec![(0xffffffff, vec![])], ..Tx::base() }),
        ("input_script_sig", Tx { inputs: vec![(0xfffffffe, vec![0x01])], ..Tx::base() }),
        ("extra_input", Tx::two_inputs(0)),
        ("output_value", Tx { output_values: vec![99_998], ..Tx::base() }),
        ("extra_output", Tx { output_values: vec![99_999, 1], ..Tx::base() }),
    ];
    for (name, tx) in variants {
        assert_ne!(digest_of(&tx), base_digest, "digest unchanged by {name}");
    }
}

#[test]
fn base_target_rejects_altered_transactions() {
    // Target = digest of base; every altered transaction must fail under the same source.
    let base = Tx::base();
    let source = source_for(&base);
    assert!(accepts(&source, &base));
    let altered = [
        ("version", Tx { version: 1, ..Tx::base() }),
        ("locktime", Tx { locktime: 1, ..Tx::base() }),
        ("sequence", Tx { inputs: vec![(0xffffffff, vec![])], ..Tx::base() }),
        ("input_script_sig", Tx { inputs: vec![(0xfffffffe, vec![0x01])], ..Tx::base() }),
        ("extra_input", Tx::two_inputs(0)),
        ("output_value", Tx { output_values: vec![99_998], ..Tx::base() }),
        ("extra_output", Tx { output_values: vec![99_999, 1], ..Tx::base() }),
    ];
    for (name, tx) in altered {
        let err = run(&source, &tx).expect_err(name);
        assert!(err.starts_with("execution:"), "{name}: unexpected stage {err}");
    }
}

#[test]
fn current_index_is_committed() {
    // Two inputs; the target is bound to index 1. Executing at index 0 must be rejected.
    let at_one = Tx::two_inputs(1);
    let source = source_for(&at_one);
    assert!(accepts(&source, &at_one));
    let at_zero = Tx::two_inputs(0);
    let err = run(&source, &at_zero).expect_err("index 0 must be rejected");
    assert!(err.starts_with("execution:"), "unexpected stage: {err}");
}
