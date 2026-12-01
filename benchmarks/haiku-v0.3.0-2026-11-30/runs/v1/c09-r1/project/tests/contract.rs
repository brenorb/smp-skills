//! Execution tests for the will-like vault (simf/contract.simf).
//!
//! Deployment keys used here are fixture keys: KEY_INHERIT=@PK1 (A-role),
//! KEY_COLD=@PK2 (B-role), KEY_REFRESH=@PK3 (C-role). Their secrets are known to the
//! fixture, so valid signatures can be produced. The sample literal keys A/B/C have
//! no known secrets here; they are only exercised for instantiation and rejection.

mod common;

use common::{evaluate, Tx};
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{bitcoin::secp256k1, BitMachine, Cmr};
use simplex::simplicityhl::{
    Arguments, TemplateAst, UnstableFeatures, Value, WitnessNameToValueMap, WitnessValues,
};
use std::{collections::HashMap, sync::Arc};

const SOURCE: &str = include_str!("../simf/contract.simf");
const PARAMS: [(&str, &str); 3] = [
    ("KEY_INHERIT", "@PK1"),
    ("KEY_COLD", "@PK2"),
    ("KEY_REFRESH", "@PK3"),
];
const INHERIT: &str = "Left(@SIG1)";
const COLD: &str = "Right(Left(@SIG2))";
const REFRESH_WITNESS: &str = "Right(Right(@SIG3))";
const INVALID_SIG: &str = "Right(Right(@INVALID))";

fn expect_ok(result: Result<(), common::Failure>, what: &str) {
    if let Err(e) = result {
        panic!("{what}: expected acceptance, got {e:?}");
    }
}

fn expect_execution_reject(result: Result<(), common::Failure>, what: &str) {
    match result {
        Ok(()) => panic!("{what}: expected rejection, but it was accepted"),
        Err(e) => assert_eq!(e.stage, "execution", "{what}: unexpected failure {e:?}"),
    }
}

// ---------- Inheritance (A) ----------

fn inherit_tx(version: u32, sequence: u32) -> Tx {
    Tx { version, sequence, ..Tx::default() }
}

#[test]
fn inherit_accepts_threshold_sequence() {
    expect_ok(evaluate(SOURCE, &PARAMS, &[("ACTION", INHERIT)], inherit_tx(2, 25920)), "25920");
}

#[test]
fn inherit_accepts_max_low16_block_distance() {
    expect_ok(evaluate(SOURCE, &PARAMS, &[("ACTION", INHERIT)], inherit_tx(2, 0x0000_ffff)), "0xffff");
}

#[test]
fn inherit_accepts_high_bits_only_in_unused_positions() {
    // bits 16..21 and 23..30 are not checked; only bit31/bit22 and low16 matter.
    expect_ok(evaluate(SOURCE, &PARAMS, &[("ACTION", INHERIT)], inherit_tx(3, 0x0001_6540)), "0x16540");
}

#[test]
fn inherit_rejects_one_below_threshold() {
    expect_execution_reject(evaluate(SOURCE, &PARAMS, &[("ACTION", INHERIT)], inherit_tx(2, 25919)), "25919");
}

#[test]
fn inherit_rejects_zero_sequence() {
    expect_execution_reject(evaluate(SOURCE, &PARAMS, &[("ACTION", INHERIT)], inherit_tx(2, 0)), "sequence 0");
}

#[test]
fn inherit_rejects_time_based_sequence() {
    // bit22 set: time units; low16 is above threshold but the lock is not a block distance.
    expect_execution_reject(evaluate(SOURCE, &PARAMS, &[("ACTION", INHERIT)], inherit_tx(2, 0x0040_6540)), "bit22");
}

#[test]
fn inherit_rejects_disabled_sequence() {
    // Default non-final sequence 0xfffffffe has bit31 set (relative lock disabled).
    expect_execution_reject(evaluate(SOURCE, &PARAMS, &[("ACTION", INHERIT)], inherit_tx(2, 0xffff_fffe)), "disabled");
    expect_execution_reject(evaluate(SOURCE, &PARAMS, &[("ACTION", INHERIT)], inherit_tx(2, 0x8000_6540)), "bit31 with value");
}

#[test]
fn inherit_rejects_version_one() {
    expect_execution_reject(evaluate(SOURCE, &PARAMS, &[("ACTION", INHERIT)], inherit_tx(1, 25920)), "version 1");
}

#[test]
fn inherit_ignores_other_input_with_large_sequence() {
    // Current input is below threshold; a second input must not satisfy the check.
    let tx = Tx { other_sequence: Some(0x0000_ffff), ..inherit_tx(2, 25919) };
    expect_execution_reject(evaluate(SOURCE, &PARAMS, &[("ACTION", INHERIT)], tx), "other input");
}

#[test]
fn inherit_rejects_wrong_key_signature() {
    expect_execution_reject(evaluate(SOURCE, &PARAMS, &[("ACTION", "Left(@SIG2)")], inherit_tx(2, 25920)), "B sig on A branch");
}

#[test]
fn inherit_rejects_invalid_signature() {
    expect_execution_reject(evaluate(SOURCE, &PARAMS, &[("ACTION", "Left(@INVALID)")], inherit_tx(2, 25920)), "zero sig");
}

#[test]
fn inherit_rejects_mutation_after_signing() {
    let tx = Tx { mutate_output_after_signing: true, ..inherit_tx(2, 25920) };
    expect_execution_reject(evaluate(SOURCE, &PARAMS, &[("ACTION", INHERIT)], tx), "mutated output");
}

// ---------- Cold spending (B) ----------

#[test]
fn cold_accepts_any_timelock_shape() {
    expect_ok(evaluate(SOURCE, &PARAMS, &[("ACTION", COLD)], Tx::default()), "default tx");
    let tx = Tx { version: 1, sequence: 0xffff_ffff, ..Tx::default() };
    expect_ok(evaluate(SOURCE, &PARAMS, &[("ACTION", COLD)], tx), "v1 final");
}

#[test]
fn cold_rejects_inheritance_key_signature() {
    // Sig from A on the cold branch, even with a timelock that would satisfy inheritance.
    expect_execution_reject(evaluate(SOURCE, &PARAMS, &[("ACTION", "Right(Left(@SIG1))")], inherit_tx(2, 25920)), "A sig on B branch");
}

#[test]
fn cold_rejects_refresh_key_signature() {
    expect_execution_reject(evaluate(SOURCE, &PARAMS, &[("ACTION", "Right(Left(@SIG3))")], Tx::default()), "C sig on B branch");
}

#[test]
fn cold_rejects_invalid_signature() {
    expect_execution_reject(evaluate(SOURCE, &PARAMS, &[("ACTION", "Right(Left(@INVALID))")], Tx::default()), "zero sig");
}

#[test]
fn cold_rejects_mutation_after_signing() {
    let tx = Tx { mutate_output_after_signing: true, ..Tx::default() };
    expect_execution_reject(evaluate(SOURCE, &PARAMS, &[("ACTION", COLD)], tx), "mutated output");
}

// ---------- Literal sample keys: instantiation and rejection only ----------

#[test]
fn literal_sample_keys_instantiate_and_reject_invalid_signatures() {
    let literal = [
        ("KEY_INHERIT", "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798"),
        ("KEY_COLD", "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5"),
        ("KEY_REFRESH", "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9"),
    ];
    expect_execution_reject(evaluate(SOURCE, &literal, &[("ACTION", "Left(@INVALID)")], inherit_tx(2, 25920)), "literal A zero sig");
    expect_execution_reject(evaluate(SOURCE, &literal, &[("ACTION", "Right(Left(@INVALID))")], Tx::default()), "literal B zero sig");
}

// ---------- Refresh (C): covenant harness with configurable outputs ----------

const CONTROL_BLOCK: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

#[derive(Clone, Debug)]
struct Out {
    script: Vec<u8>,
    asset: u8,
    value: u64,
}

fn out(script: &[u8], asset: u8, value: u64) -> Out {
    Out { script: script.to_vec(), asset, value }
}

fn keys() -> Vec<secp256k1::Keypair> {
    let secp = secp256k1::Secp256k1::new();
    (1..=8u8)
        .map(|n| {
            let mut bytes = [0u8; 32];
            bytes[31] = n;
            let secret = secp256k1::SecretKey::from_slice(&bytes).unwrap();
            secp256k1::Keypair::from_secret_key(&secp, &secret)
        })
        .collect()
}

fn xonly(n: usize) -> String {
    hex::encode(keys()[n - 1].x_only_public_key().0.serialize())
}

fn env(cmr: Cmr, input_script: &[u8], outs: &[Out]) -> ElementsEnv<Arc<elements::Transaction>> {
    let tx = elements::Transaction {
        version: 2,
        lock_time: elements::LockTime::from_consensus(0),
        input: vec![elements::TxIn {
            sequence: elements::Sequence(0xffff_fffe),
            ..Default::default()
        }],
        output: outs
            .iter()
            .map(|o| elements::TxOut {
                asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array([o.asset; 32])),
                value: confidential::Value::Explicit(o.value),
                script_pubkey: elements::Script::from(o.script.clone()),
                ..Default::default()
            })
            .collect(),
    };
    let utxos = vec![ElementsUtxo {
        script_pubkey: elements::Script::from(input_script.to_vec()),
        asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array([1; 32])),
        value: confidential::Value::Explicit(100_000),
    }];
    let mut ctrl = vec![0xbe];
    ctrl.extend(hex::decode(CONTROL_BLOCK).unwrap());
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

/// Signs the transaction whose outputs are `signed`, then executes against `exec`.
/// Errors are prefixed with their stage: compilation/arguments/witness-parsing/satisfaction/execution.
fn refresh_run(witness: &str, input_script: &[u8], signed: &[Out], exec: &[Out]) -> Result<(), String> {
    let template = TemplateAst::new_with_unstable(SOURCE, &UnstableFeatures::all(), Box::new(ElementsJetHinter))
        .map_err(|e| format!("compilation: {e}"))?;
    let mut arguments = HashMap::new();
    for (name, ty) in template.parameters().iter() {
        let n = match name.as_str() {
            "KEY_INHERIT" => 1,
            "KEY_COLD" => 2,
            "KEY_REFRESH" => 3,
            other => return Err(format!("arguments: unexpected parameter {other}")),
        };
        let value = Value::parse_from_str(&format!("0x{}", xonly(n)), ty).map_err(|e| format!("arguments: {e}"))?;
        arguments.insert(name.clone(), value);
    }
    let program = template
        .instantiate(Arguments::from_map(arguments), false)
        .map_err(|e| format!("arguments: {e}"))?;
    let cmr = program.commit().cmr();

    let signing_env = env(cmr, input_script, signed);
    let hash = signing_env.c_tx_env().sighash_all().to_byte_array();
    let message = secp256k1::Message::from_digest(hash);
    let secp = secp256k1::Secp256k1::new();
    let ks = keys();
    let mut text = witness.to_string();
    for (i, kp) in ks.iter().take(3).enumerate() {
        let sig = secp.sign_schnorr_no_aux_rand(&message, kp);
        text = text.replace(&format!("@SIG{}", i + 1), &format!("0x{sig}"));
    }
    text = text.replace("@INVALID", &format!("0x{}", "00".repeat(64)));

    let mut witnesses = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        let value = Value::parse_from_str(&text, ty).map_err(|e| format!("witness-parsing: {e}"))?;
        witnesses.insert(name.clone(), value);
    }
    let satisfied = program
        .satisfy(WitnessValues::from_map(witnesses))
        .map_err(|e| format!("satisfaction: {e}"))?;

    let exec_env = env(cmr, input_script, exec);
    let redeem = satisfied
        .redeem()
        .prune(&exec_env)
        .map_err(|e| format!("execution: {e}"))?;
    let mut machine = BitMachine::for_program(&redeem).map_err(|e| format!("execution: {e}"))?;
    machine.exec(&redeem, &exec_env).map_err(|e| format!("execution: {e}"))?;
    Ok(())
}

const S: &[u8] = &[0x51, 0x20, 0xaa, 0xbb];
const T: &[u8] = &[0x52, 0x20, 0xcc, 0xdd];
const EMPTY: &[u8] = &[];

fn refresh_ok(what: &str, outs: &[Out]) {
    if let Err(e) = refresh_run(REFRESH_WITNESS, S, outs, outs) {
        panic!("{what}: expected acceptance, got {e}");
    }
}

fn refresh_reject(what: &str, witness: &str, signed: &[Out], exec: &[Out]) {
    match refresh_run(witness, S, signed, exec) {
        Ok(()) => panic!("{what}: expected rejection, but it was accepted"),
        Err(e) => assert!(e.starts_with("execution:"), "{what}: unexpected failure {e}"),
    }
}

#[test]
fn refresh_accepts_same_script_and_native_fee_output() {
    refresh_ok("basic refresh", &[out(S, 1, 99_000), out(EMPTY, 1, 1_000)]);
}

#[test]
fn refresh_does_not_preserve_output0_amount_or_asset() {
    refresh_ok("changed asset/amount", &[out(S, 7, 1), out(EMPTY, 1, 50)]);
}

#[test]
fn refresh_does_not_fix_fee_asset_or_cap_fee() {
    refresh_ok("fee in other asset, large", &[out(S, 1, 99_000), out(EMPTY, 9, 90_000)]);
}

#[test]
fn refresh_rejects_single_output() {
    refresh_reject("one output", REFRESH_WITNESS, &[out(S, 1, 100_000)], &[out(S, 1, 100_000)]);
}

#[test]
fn refresh_rejects_three_outputs() {
    let outs = [out(S, 1, 1), out(EMPTY, 1, 1), out(EMPTY, 1, 1)];
    refresh_reject("three outputs", REFRESH_WITNESS, &outs, &outs);
}

#[test]
fn refresh_rejects_changed_output0_script() {
    refresh_reject("script changed", REFRESH_WITNESS, &[out(T, 1, 99_000), out(EMPTY, 1, 1_000)], &[out(T, 1, 99_000), out(EMPTY, 1, 1_000)]);
}

#[test]
fn refresh_rejects_nonempty_output1_script() {
    let outs = [out(S, 1, 99_000), out(&[0x51], 1, 1_000)];
    refresh_reject("output1 not fee", REFRESH_WITNESS, &outs, &outs);
}

#[test]
fn refresh_rejects_output1_with_script_hash_of_fee_like_value() {
    // Same script as the covenant on output1 is still a non-fee output.
    let outs = [out(S, 1, 99_000), out(S, 1, 1_000)];
    refresh_reject("output1 covenant script", REFRESH_WITNESS, &outs, &outs);
}

#[test]
fn refresh_rejects_invalid_signature() {
    refresh_reject("zero sig", INVALID_SIG, &[out(S, 1, 99_000), out(EMPTY, 1, 1_000)], &[out(S, 1, 99_000), out(EMPTY, 1, 1_000)]);
}

#[test]
fn refresh_rejects_wrong_key_signature() {
    refresh_reject("B sig on C branch", "Right(Right(@SIG2))", &[out(S, 1, 99_000), out(EMPTY, 1, 1_000)], &[out(S, 1, 99_000), out(EMPTY, 1, 1_000)]);
}

#[test]
fn refresh_rejects_mutation_after_signing() {
    refresh_reject(
        "output changed after signing",
        REFRESH_WITNESS,
        &[out(S, 1, 99_000), out(EMPTY, 1, 1_000)],
        &[out(S, 1, 98_000), out(EMPTY, 1, 2_000)],
    );
}
