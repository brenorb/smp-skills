//! Offline execution tests for the will-like vault (simf/contract.simf).
//!
//! The harness follows the bundled fixture's pipeline (instantiate, sign the real
//! `sighash_all` of the transaction environment, satisfy, prune, BitMachine exec), but
//! builds a multi-output environment with a real spent-script commitment because the
//! refresh branch constrains output scripts and output count.
#![allow(dead_code)]
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{bitcoin::secp256k1, BitMachine, Cmr};
use simplex::simplicityhl::{
    Arguments, TemplateAst, UnstableFeatures, Value, WitnessNameToValueMap, WitnessValues,
};
use std::{collections::HashMap, sync::Arc};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Sample literals assigned to the vault roles.
const KEY_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const KEY_B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const KEY_C: &str = "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9";

// Witness paths. @SIG1/@SIG2/@SIG3 are full-digest signatures by secret keys 1/2/3 (= A/B/C).
const INHERIT: &str = "Left(@SIG1)";
const COLD: &str = "Right(Left(@SIG2))";
const REFRESH: &str = "Right(Right(@SIG3))";

fn explicit_asset(byte: u8) -> confidential::Asset {
    confidential::Asset::Explicit(elements::AssetId::from_byte_array([byte; 32]))
}

/// Non-empty script of the vault UTXO being spent.
fn covenant_script() -> elements::Script {
    elements::Script::from(vec![0x51, 0x52])
}

fn other_script() -> elements::Script {
    elements::Script::from(vec![0x51, 0x53])
}

fn out(script: elements::Script, value: u64) -> elements::TxOut {
    elements::TxOut {
        asset: explicit_asset(1),
        value: confidential::Value::Explicit(value),
        script_pubkey: script,
        ..Default::default()
    }
}

/// Native fee shape: empty script, explicit asset, explicit value.
fn fee(value: u64) -> elements::TxOut {
    out(elements::Script::new(), value)
}

fn refresh_outputs() -> Vec<elements::TxOut> {
    vec![out(covenant_script(), 99_000), fee(1_000)]
}

#[derive(Clone)]
pub struct Tx {
    pub version: u32,
    pub locktime: u32,
    pub sequence: u32,
    pub other_sequence: Option<u32>,
    pub input_script: elements::Script,
    pub outputs: Vec<elements::TxOut>,
    /// When set, execution uses these outputs while signatures cover `outputs`.
    pub tampered_outputs: Option<Vec<elements::TxOut>>,
}

impl Default for Tx {
    fn default() -> Self {
        Self {
            version: 2,
            locktime: 0,
            sequence: 0xfffffffe,
            other_sequence: None,
            input_script: covenant_script(),
            outputs: refresh_outputs(),
            tampered_outputs: None,
        }
    }
}

fn with_sequence(sequence: u32, version: u32) -> Tx {
    Tx { sequence, version, ..Tx::default() }
}

fn build_tx(spec: &Tx, outputs: &[elements::TxOut]) -> elements::Transaction {
    let mut input = vec![elements::TxIn {
        sequence: elements::Sequence(spec.sequence),
        ..Default::default()
    }];
    if let Some(seq) = spec.other_sequence {
        input.push(elements::TxIn {
            sequence: elements::Sequence(seq),
            ..Default::default()
        });
    }
    elements::Transaction {
        version: spec.version,
        lock_time: elements::LockTime::from_consensus(spec.locktime),
        input,
        output: outputs.to_vec(),
    }
}

fn environment(cmr: Cmr, spec: &Tx, outputs: &[elements::TxOut]) -> ElementsEnv<Arc<elements::Transaction>> {
    let tx = build_tx(spec, outputs);
    let utxos = (0..tx.input.len())
        .map(|i| ElementsUtxo {
            script_pubkey: if i == 0 {
                spec.input_script.clone()
            } else {
                elements::Script::new()
            },
            asset: explicit_asset(1),
            value: confidential::Value::Explicit(100_000),
        })
        .collect();
    // Control block: leaf version 0xbe + internal key from the fixture.
    let ctrl = hex_bytes(
        "be50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0",
    );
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

fn hex_bytes(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Test-only secret keys 1, 2, 3.
fn keys() -> Vec<secp256k1::Keypair> {
    let secp = secp256k1::Secp256k1::new();
    (1..=3u8)
        .map(|n| {
            let mut bytes = [0; 32];
            bytes[31] = n;
            let secret = secp256k1::SecretKey::from_slice(&bytes).unwrap();
            secp256k1::Keypair::from_secret_key(&secp, &secret)
        })
        .collect()
}

fn fill(text: &str, sigs: &[String]) -> String {
    let mut text = text.replace("@INVALID", &format!("0x{}", "00".repeat(64)));
    for (i, sig) in sigs.iter().enumerate() {
        text = text.replace(&format!("@SIG{}", i + 1), sig);
    }
    text
}

/// Instantiates the vault with the sample keys A/B/C, satisfies it with `path`, and
/// executes it. Errors carry a stage prefix: compilation/arguments/witness-parsing/
/// satisfaction/execution.
fn run(path: &str, tx: &Tx) -> Result<(), String> {
    let template = TemplateAst::new_with_unstable(
        SOURCE,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| format!("compilation: {e}"))?;

    let mut arguments = HashMap::new();
    for (name, ty) in template.parameters().iter() {
        let text = match name.as_str() {
            "HEIR_KEY" => KEY_A,
            "COLD_KEY" => KEY_B,
            "HOT_KEY" => KEY_C,
            other => return Err(format!("arguments: unexpected parameter {other}")),
        };
        let value = Value::parse_from_str(text, ty).map_err(|e| format!("arguments: {e}"))?;
        arguments.insert(name.clone(), value);
    }
    let program = template
        .instantiate(Arguments::from_map(arguments), false)
        .map_err(|e| format!("arguments: {e}"))?;

    let signing_env = environment(program.commit().cmr(), tx, &tx.outputs);
    let hash = signing_env.c_tx_env().sighash_all().to_byte_array();
    let message = secp256k1::Message::from_digest(hash);
    let secp = secp256k1::Secp256k1::new();
    let sigs: Vec<String> = keys()
        .iter()
        .map(|key| format!("0x{}", secp.sign_schnorr_no_aux_rand(&message, key)))
        .collect();

    let text = fill(path, &sigs);
    let mut witnesses = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        if name.as_str() == "SPEND_PATH" {
            let value = Value::parse_from_str(&text, ty)
                .map_err(|e| format!("witness-parsing: {e}"))?;
            witnesses.insert(name.clone(), value);
        }
    }
    let satisfied = program
        .satisfy(WitnessValues::from_map(witnesses))
        .map_err(|e| format!("satisfaction: {e}"))?;

    let executed_outputs = tx.tampered_outputs.as_deref().unwrap_or(tx.outputs.as_slice());
    let env = environment(program.commit().cmr(), tx, executed_outputs);
    let redeem = satisfied
        .redeem()
        .prune(&env)
        .map_err(|e| format!("execution: {e}"))?;
    let mut machine = BitMachine::for_program(&redeem).map_err(|e| format!("execution: {e}"))?;
    machine
        .exec(&redeem, &env)
        .map_err(|e| format!("execution: {e}"))?;
    Ok(())
}

fn accept(path: &str, tx: &Tx) {
    if let Err(e) = run(path, tx) {
        panic!("expected acceptance of {path}, got: {e}");
    }
}

fn reject(path: &str, tx: &Tx) {
    match run(path, tx) {
        Ok(()) => panic!("expected rejection of {path}, but it executed"),
        Err(e) => assert!(
            e.starts_with("execution:"),
            "expected an execution-stage rejection of {path}, got: {e}"
        ),
    }
}

// ---------------------------------------------------------------- fixture sanity

#[test]
fn sample_keys_match_literals() {
    let literals = [KEY_A, KEY_B, KEY_C];
    for (key, literal) in keys().iter().zip(literals) {
        let xonly = key.x_only_public_key().0.serialize();
        assert_eq!(format!("0x{}", to_hex(&xonly)), literal);
    }
}

#[test]
fn source_declares_three_deployment_parameters() {
    let template = TemplateAst::new_with_unstable(
        SOURCE,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .expect("source compiles");
    let types: Vec<_> = template.parameters().iter().map(|(n, t)| (n.clone(), t.clone())).collect();
    assert_eq!(types.len(), 3, "expected HEIR_KEY, COLD_KEY, HOT_KEY");
}

// ---------------------------------------------------------------- inheritance (A)

#[test]
fn inheritance_accepts_block_delay_at_threshold() {
    accept(INHERIT, &with_sequence(25920, 2));
}

#[test]
fn inheritance_accepts_larger_block_delay() {
    accept(INHERIT, &with_sequence(0xffff, 2));
    accept(INHERIT, &with_sequence(30000, 3));
}

#[test]
fn inheritance_ignores_bits_outside_low16() {
    // Bits 16-21 are not part of the block distance; low16 = 25920 still passes.
    accept(INHERIT, &with_sequence(0x0001_0000 | 25920, 2));
}

#[test]
fn inheritance_rejects_below_threshold() {
    reject(INHERIT, &with_sequence(25919, 2));
    reject(INHERIT, &with_sequence(0, 2));
}

#[test]
fn inheritance_rejects_version_below_two() {
    reject(INHERIT, &with_sequence(25920, 1));
    reject(INHERIT, &with_sequence(30000, 0));
}

#[test]
fn inheritance_rejects_time_based_sequence() {
    // bit22 set = 512-second units; must not be accepted as a block delay.
    reject(INHERIT, &with_sequence(0x0040_0000 | 30000, 2));
}

#[test]
fn inheritance_rejects_disabled_sequence() {
    // bit31 set disables the relative lock; default 0xfffffffe is disabled.
    reject(INHERIT, &with_sequence(0x8000_0000 | 30000, 2));
    reject(INHERIT, &with_sequence(0xfffffffe, 2));
    reject(INHERIT, &with_sequence(0xffffffff, 2));
}

#[test]
fn inheritance_rejects_when_only_another_input_has_delay() {
    // No aggregate relative-distance check: a large sequence on another input must not help.
    let tx = Tx { other_sequence: Some(30000), ..with_sequence(0, 2) };
    reject(INHERIT, &tx);
}

#[test]
fn inheritance_accepts_with_other_input_present_when_current_is_valid() {
    let tx = Tx { other_sequence: Some(0), ..with_sequence(25920, 2) };
    accept(INHERIT, &tx);
}

#[test]
fn inheritance_rejects_invalid_signature() {
    reject("Left(@INVALID)", &with_sequence(25920, 2));
}

#[test]
fn inheritance_rejects_wrong_key_signature() {
    // Key B's signature in the heir slot.
    reject("Left(@SIG2)", &with_sequence(25920, 2));
}

#[test]
fn inheritance_rejects_output_tampered_after_signing() {
    let tx = Tx {
        tampered_outputs: Some(vec![out(covenant_script(), 98_000), fee(2_000)]),
        ..with_sequence(25920, 2)
    };
    reject(INHERIT, &tx);
}

// ---------------------------------------------------------------- cold spending (B)

#[test]
fn cold_accepts_with_no_extra_constraints() {
    accept(COLD, &Tx::default());
    accept(COLD, &with_sequence(0, 1));
    accept(COLD, &with_sequence(0xffffffff, 2));
}

#[test]
fn cold_accepts_arbitrary_outputs() {
    let tx = Tx {
        outputs: vec![out(other_script(), 5_000), out(other_script(), 90_000)],
        ..Tx::default()
    };
    accept(COLD, &tx);
}

#[test]
fn cold_rejects_wrong_key_signature() {
    reject("Right(Left(@SIG1))", &Tx::default());
    reject("Right(Left(@SIG3))", &Tx::default());
}

#[test]
fn cold_rejects_invalid_signature() {
    reject("Right(Left(@INVALID))", &Tx::default());
}

#[test]
fn cold_rejects_output_tampered_after_signing() {
    let tx = Tx {
        tampered_outputs: Some(vec![out(other_script(), 1)]),
        ..Tx::default()
    };
    reject(COLD, &tx);
}

// ---------------------------------------------------------------- refresh (C)

#[test]
fn refresh_accepts_canonical_two_output_refresh() {
    accept(REFRESH, &Tx::default());
}

#[test]
fn refresh_does_not_preserve_amount_or_cap_fee() {
    // Output0 value reduced by 2,000 sats; the fee output is not tied to any amount.
    let tx = Tx {
        outputs: vec![out(covenant_script(), 98_000), fee(2_000)],
        ..Tx::default()
    };
    accept(REFRESH, &tx);
    let tx = Tx {
        outputs: vec![out(covenant_script(), 100_000), fee(1)],
        ..Tx::default()
    };
    accept(REFRESH, &tx);
}

#[test]
fn refresh_does_not_fix_fee_asset() {
    let other_asset_fee = elements::TxOut {
        asset: explicit_asset(7),
        value: confidential::Value::Explicit(1_000),
        script_pubkey: elements::Script::new(),
        ..Default::default()
    };
    let tx = Tx {
        outputs: vec![out(covenant_script(), 99_000), other_asset_fee],
        ..Tx::default()
    };
    accept(REFRESH, &tx);
}

#[test]
fn refresh_rejects_changed_covenant_script() {
    let tx = Tx {
        outputs: vec![out(other_script(), 99_000), fee(1_000)],
        ..Tx::default()
    };
    reject(REFRESH, &tx);
}

#[test]
fn refresh_rejects_output0_and_fee_swapped() {
    // Output0 is now the empty-script fee shape, so its script hash differs.
    let tx = Tx {
        outputs: vec![fee(1_000), out(covenant_script(), 99_000)],
        ..Tx::default()
    };
    reject(REFRESH, &tx);
}

#[test]
fn refresh_rejects_single_output() {
    let tx = Tx {
        outputs: vec![out(covenant_script(), 100_000)],
        ..Tx::default()
    };
    reject(REFRESH, &tx);
}

#[test]
fn refresh_rejects_three_outputs() {
    let tx = Tx {
        outputs: vec![out(covenant_script(), 98_000), fee(1_000), fee(1_000)],
        ..Tx::default()
    };
    reject(REFRESH, &tx);
}

#[test]
fn refresh_rejects_non_fee_output1() {
    // Output1 has a non-empty script, so it is not a native fee output.
    let tx = Tx {
        outputs: vec![out(covenant_script(), 99_000), out(other_script(), 1_000)],
        ..Tx::default()
    };
    reject(REFRESH, &tx);
}

#[test]
fn refresh_rejects_wrong_key_signatures() {
    reject("Right(Right(@SIG1))", &Tx::default());
    reject("Right(Right(@SIG2))", &Tx::default());
}

#[test]
fn refresh_rejects_invalid_signature() {
    reject("Right(Right(@INVALID))", &Tx::default());
}

#[test]
fn refresh_rejects_output_tampered_after_signing() {
    let tx = Tx {
        tampered_outputs: Some(vec![out(covenant_script(), 98_000), fee(2_000)]),
        ..Tx::default()
    };
    reject(REFRESH, &tx);
}

#[test]
fn refresh_signature_is_bound_to_output_count() {
    // A signature over the 2-output digest must not verify for a 3-output execution.
    let tx = Tx {
        outputs: refresh_outputs(),
        tampered_outputs: Some(vec![out(covenant_script(), 99_000), fee(1_000), fee(0)]),
        ..Tx::default()
    };
    reject(REFRESH, &tx);
}
