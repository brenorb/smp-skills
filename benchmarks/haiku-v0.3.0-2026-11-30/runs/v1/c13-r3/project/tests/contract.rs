//! Offline execution tests for simf/contract.simf (fee-ceiling signed spend).
//!
//! Two sources are exercised:
//! - `SOURCE`: the real contract. Its signed message is H(G || T || E || BE32(i)), which these
//!   tests cannot reproduce (no secret for key 9bef...; the native jets for T/E are not exposed to
//!   Rust). Rejections of wrong/invalid signatures are checked against it.
//! - `VARIANT`: a test-only copy whose single BIP340 check signs `jet::sig_all_hash()` instead of
//!   the custom message. It lets valid signatures exercise the fee-ceiling, lock-time and output0
//!   rules. It does NOT test the custom digest.
#![allow(dead_code)]
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential, hashes::sha256};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{BitMachine, Cmr, bitcoin::secp256k1};
use simplex::simplicityhl::{
    Arguments, TemplateAst, UnstableFeatures, Value, WitnessNameToValueMap, WitnessValues,
};
use std::{collections::HashMap, sync::Arc};

const SOURCE: &str = include_str!("../simf/contract.simf");
const VARIANT_FROM: &str = "jet::bip_0340_verify((pk, msg), sig);";
const VARIANT_TO: &str = "jet::bip_0340_verify((pk, jet::sig_all_hash()), sig);";
/// The requested deployment key. Its secret is not available to these tests.
const DEPLOYED_KEY: &str = "0x9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964";
const EPOCH: u32 = 1734967235;

#[derive(Clone, Debug)]
pub struct Output {
    asset: [u8; 32],
    value: u64,
    script: Vec<u8>,
}

/// Ordinary output (asset [1; 32], non-empty script; not a fee output).
pub fn pay(value: u64) -> Output {
    Output { asset: [1; 32], value, script: vec![0x51] }
}
/// Fee output (empty script) in the native asset 0x00..00.
pub fn fee(value: u64) -> Output {
    Output { asset: [0; 32], value, script: vec![] }
}
/// Fee output (empty script) in another asset; the ceiling ignores it.
pub fn fee_other(value: u64) -> Output {
    Output { asset: [2; 32], value, script: vec![] }
}

#[derive(Clone, Debug)]
pub struct Tx {
    pub locktime: u32,
    pub sequence: u32,
    pub version: u32,
    pub outputs: Vec<Output>,
}

impl Tx {
    /// Version 2, non-final sequence, one input.
    pub fn with(locktime: u32, outputs: Vec<Output>) -> Self {
        Tx { locktime, sequence: 0xfffffffe, version: 2, outputs }
    }
}

#[derive(Debug)]
pub struct Failure {
    pub stage: &'static str,
    pub message: String,
}

fn fail(stage: &'static str, message: impl ToString) -> Failure {
    Failure { stage, message: message.to_string() }
}

fn environment(cmr: Cmr, tx: &Tx) -> ElementsEnv<Arc<elements::Transaction>> {
    let inputs = vec![elements::TxIn {
        sequence: elements::Sequence(tx.sequence),
        ..Default::default()
    }];
    let utxos = inputs
        .iter()
        .map(|_| ElementsUtxo {
            script_pubkey: elements::Script::new(),
            asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array([1; 32])),
            value: confidential::Value::Explicit(100_000),
        })
        .collect();
    let output = tx
        .outputs
        .iter()
        .map(|o| elements::TxOut {
            asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array(o.asset)),
            value: confidential::Value::Explicit(o.value),
            script_pubkey: elements::Script::from(o.script.clone()),
            ..Default::default()
        })
        .collect();
    let etx = elements::Transaction {
        version: tx.version,
        lock_time: elements::LockTime::from_consensus(tx.locktime),
        input: inputs,
        output,
    };
    let mut ctrl = vec![0xbe];
    ctrl.extend(
        hex::decode("50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0").unwrap(),
    );
    ElementsEnv::new(
        Arc::new(etx),
        utxos,
        0,
        cmr,
        elements::taproot::ControlBlock::from_slice(&ctrl).unwrap(),
        None,
        elements::BlockHash::from_byte_array([0; 32]),
    )
}

fn keys() -> Vec<secp256k1::Keypair> {
    let secp = secp256k1::Secp256k1::new();
    (1..=8)
        .map(|n| {
            let mut bytes = [0; 32];
            bytes[31] = n;
            let secret = secp256k1::SecretKey::from_slice(&bytes).unwrap();
            secp256k1::Keypair::from_secret_key(&secp, &secret)
        })
        .collect()
}

/// x-only public key of fixture key `index` (1..=8) as a 0x-prefixed literal.
pub fn pubkey_hex(index: usize) -> String {
    format!("0x{}", keys()[index - 1].x_only_public_key().0)
}

/// Substitutes @PKn, @SIGn, @ALLn (native sig_all_hash) and @INVALID.
/// `digest` is what @SIGn signs; None makes @SIGn an invalid zero signature.
fn replace(text: &str, digest: Option<[u8; 32]>, sighash: [u8; 32]) -> String {
    let secp = secp256k1::Secp256k1::new();
    let zero = format!("0x{}", "00".repeat(64));
    let mut text = text.to_string();
    for (i, key) in keys().iter().enumerate() {
        let n = i + 1;
        let sign = |msg: [u8; 32]| {
            format!(
                "0x{}",
                secp.sign_schnorr_no_aux_rand(&secp256k1::Message::from_digest(msg), key)
            )
        };
        text = text.replace(&format!("@PK{n}"), &format!("0x{}", key.x_only_public_key().0));
        let custom = digest.map(sign).unwrap_or_else(|| zero.clone());
        text = text.replace(&format!("@SIG{n}"), &custom);
        text = text.replace(&format!("@ALL{n}"), &sign(sighash));
    }
    text.replace("@INVALID", &zero)
}

fn replace_keys(text: &str) -> String {
    let mut text = text.to_string();
    for (i, key) in keys().iter().enumerate() {
        text = text.replace(&format!("@PK{}", i + 1), &format!("0x{}", key.x_only_public_key().0));
    }
    text
}

/// Evaluates `source` with the given arguments and witnesses. `signed` fixes the signatures
/// (made over its environment); `actual` is the transaction the spend executes against.
pub fn evaluate(
    source: &str,
    arguments: &[(&str, &str)],
    witnesses: &[(&str, &str)],
    signed: &Tx,
    actual: &Tx,
) -> Result<(), Failure> {
    let template = TemplateAst::new_with_unstable(
        source,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| fail("compilation", e))?;
    let mut args = HashMap::new();
    for (name, ty) in template.parameters().iter() {
        let text = arguments
            .iter()
            .find(|(k, _)| *k == name.as_str())
            .map(|(_, v)| *v)
            .ok_or_else(|| fail("arguments", format!("missing argument {name}")))?;
        let value = Value::parse_from_str(&replace_keys(text), ty).map_err(|e| fail("arguments", e))?;
        args.insert(name.clone(), value);
    }
    let program = template
        .instantiate(Arguments::from_map(args), false)
        .map_err(|e| fail("arguments", e))?;
    let cmr = program.commit().cmr();

    let signing_env = environment(cmr, signed);
    let sighash = signing_env.c_tx_env().sighash_all().to_byte_array();
    // The real contract's @SIGn cannot be produced here; only the variant signs sig_all_hash.
    let digest = if source == SOURCE { None } else { Some(sighash) };

    let mut wit = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        if let Some((_, text)) = witnesses.iter().find(|(k, _)| *k == name.as_str()) {
            let value = Value::parse_from_str(&replace(text, digest, sighash), ty)
                .map_err(|e| fail("witness-parsing", e))?;
            wit.insert(name.clone(), value);
        }
    }
    let satisfied = program
        .satisfy(WitnessValues::from_map(wit))
        .map_err(|e| fail("satisfaction", e))?;
    let env = environment(cmr, actual);
    let redeem = satisfied
        .redeem()
        .prune(&env)
        .map_err(|e| fail("execution", e))?;
    let mut machine = BitMachine::for_program(&redeem).map_err(|e| fail("execution", e))?;
    machine.exec(&redeem, &env).map_err(|e| fail("execution", e))?;
    Ok(())
}

/// Test-only variant: identical except the BIP340 message is the native sig_all_hash.
fn variant() -> String {
    assert!(SOURCE.contains(VARIANT_FROM), "variant anchor missing");
    SOURCE.replace(VARIANT_FROM, VARIANT_TO)
}

const SIGNER: &[(&str, &str)] = &[("SIGNER", "@PK1")];
const SIG1: &[(&str, &str)] = &[("SIG", "@SIG1")];

fn accepted(signed: &Tx, actual: &Tx) {
    let src = variant();
    if let Err(e) = evaluate(&src, SIGNER, SIG1, signed, actual) {
        panic!("expected acceptance, got {} failure: {}", e.stage, e.message);
    }
}

fn rejected(signed: &Tx, actual: &Tx) {
    let src = variant();
    let e = evaluate(&src, SIGNER, SIG1, signed, actual).expect_err("expected rejection");
    assert_eq!(e.stage, "execution", "unexpected failure stage: {}", e.message);
}

// ---------------------------------------------------------------- fixtures and primitives

#[test]
fn fixture_key_is_not_the_deployed_key() {
    assert_ne!(pubkey_hex(1), DEPLOYED_KEY);
}

/// Compiles and runs a unit-returning program in a transaction environment.
fn run_source(source: &str, witnesses: &[(&str, &str)]) -> Result<(), String> {
    let template = TemplateAst::new_with_unstable(
        source,
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| format!("compile: {e}"))?;
    let program = template
        .instantiate(Arguments::from_map(HashMap::new()), false)
        .map_err(|e| format!("arguments: {e}"))?;
    let mut wit = HashMap::new();
    for (name, ty) in template.witness_types().iter() {
        if let Some((_, text)) = witnesses.iter().find(|(k, _)| *k == name.as_str()) {
            wit.insert(name.clone(), Value::parse_from_str(text, ty).map_err(|e| format!("{e}"))?);
        }
    }
    let satisfied = program
        .satisfy(WitnessValues::from_map(wit))
        .map_err(|e| format!("satisfaction: {e}"))?;
    let env = environment(program.commit().cmr(), &Tx::with(EPOCH, vec![pay(1)]));
    let redeem = satisfied.redeem().prune(&env).map_err(|e| format!("execution: {e}"))?;
    let mut machine = BitMachine::for_program(&redeem).map_err(|e| format!("execution: {e}"))?;
    machine.exec(&redeem, &env).map_err(|e| format!("execution: {e}"))?;
    Ok(())
}

#[test]
fn streaming_sha256_matches_native_concatenation() {
    // add_4 (BE32 of 2) then add_32 must equal SHA256 over the 36-byte concatenation.
    let source = "fn main() {
        let ctx: Ctx8 = jet::sha_256_ctx_8_init();
        let ctx: Ctx8 = jet::sha_256_ctx_8_add_4(ctx, 2);
        let ctx: Ctx8 = jet::sha_256_ctx_8_add_32(ctx, 0x1111111111111111111111111111111111111111111111111111111111111111);
        let expected: u256 = witness::EXPECTED;
        assert!(jet::eq_256(jet::sha_256_ctx_8_finalize(ctx), expected));
    }";
    let mut bytes = vec![0, 0, 0, 2];
    bytes.extend([0x11u8; 32]);
    let good = format!("0x{}", sha256::Hash::hash(&bytes));
    run_source(source, &[("EXPECTED", &good)]).expect("streaming hash matches");

    let mut other = bytes.clone();
    other[3] = 3; // BE32(3) must not match BE32(2)
    let bad = format!("0x{}", sha256::Hash::hash(&other));
    assert!(run_source(source, &[("EXPECTED", &bad)]).is_err());
}

#[test]
fn widening_multiply_produces_full_64_bit_value() {
    // The ceiling relies on multiply_32(x, 1) returning the full 64-bit value of x.
    let source = "fn main() {
        let wide: u64 = jet::multiply_32(4294967295, 1);
        assert!(jet::eq_64(wide, 4294967295));
    }";
    run_source(source, &[]).expect("widening keeps the value");
}

// ---------------------------------------------------------------- real contract

#[test]
fn real_contract_rejects_signature_over_native_sighash() {
    let tx = Tx::with(EPOCH, vec![pay(90_000)]);
    let e = evaluate(SOURCE, SIGNER, &[("SIG", "@ALL1")], &tx, &tx).expect_err("sighash sig rejected");
    assert_eq!(e.stage, "execution", "unexpected failure stage: {}", e.message);
}

#[test]
fn real_contract_rejects_invalid_signature() {
    let tx = Tx::with(EPOCH, vec![pay(90_000)]);
    let e = evaluate(SOURCE, SIGNER, &[("SIG", "@INVALID")], &tx, &tx).expect_err("invalid sig rejected");
    assert_eq!(e.stage, "execution", "unexpected failure stage: {}", e.message);
}

#[test]
fn real_contract_rejects_fixture_key_under_deployed_literal() {
    let tx = Tx::with(EPOCH, vec![pay(90_000)]);
    let e = evaluate(SOURCE, &[("SIGNER", DEPLOYED_KEY)], &[("SIG", "@ALL1")], &tx, &tx)
        .expect_err("fixture-key signature must not verify for the deployed key");
    assert_eq!(e.stage, "execution", "unexpected failure stage: {}", e.message);
}

// ---------------------------------------------------------------- variant: acceptance

#[test]
fn accepts_no_fee_at_epoch_base() {
    let tx = Tx::with(EPOCH, vec![pay(90_000)]);
    accepted(&tx, &tx);
}

#[test]
fn accepts_native_fee_one_below_ceiling() {
    let tx = Tx::with(EPOCH, vec![pay(90_000), fee(999)]);
    accepted(&tx, &tx);
}

#[test]
fn accepts_fee_one_below_ceiling_after_lock_time_grows() {
    // elapsed = 500, ceiling = 1500.
    let tx = Tx::with(EPOCH + 500, vec![pay(90_000), fee(1499)]);
    accepted(&tx, &tx);
}

#[test]
fn accepts_fee_one_below_ceiling_at_max_lock_time() {
    // elapsed = 2_560_000_060, ceiling = 2_560_001_060 (needs 64-bit ceiling).
    let tx = Tx::with(u32::MAX, vec![pay(90_000), fee(2_560_001_059)]);
    accepted(&tx, &tx);
}

#[test]
fn fee_in_other_assets_is_not_counted() {
    let tx = Tx::with(EPOCH, vec![pay(90_000), fee_other(5_000), fee(999)]);
    accepted(&tx, &tx);
}

// ---------------------------------------------------------------- variant: fee ceiling

#[test]
fn rejects_native_fee_equal_to_ceiling() {
    let tx = Tx::with(EPOCH, vec![pay(90_000), fee(1000)]);
    rejected(&tx, &tx);
}

#[test]
fn rejects_native_fee_above_ceiling() {
    let tx = Tx::with(EPOCH, vec![pay(90_000), fee(1001)]);
    rejected(&tx, &tx);
}

#[test]
fn ceiling_boundary_moves_with_lock_time() {
    // elapsed = 500 -> ceiling 1500: fee 1500 must be rejected.
    let tx = Tx::with(EPOCH + 500, vec![pay(90_000), fee(1500)]);
    rejected(&tx, &tx);
}

#[test]
fn fee_sums_over_all_native_fee_outputs() {
    // 600 + 400 = 1000 is not strictly below the 1000 ceiling.
    let tx = Tx::with(EPOCH, vec![pay(90_000), fee(600), fee(400)]);
    rejected(&tx, &tx);
}

#[test]
fn rejects_fee_beyond_u32_range_at_epoch_base() {
    let tx = Tx::with(EPOCH, vec![pay(90_000), fee(4_294_967_296)]);
    rejected(&tx, &tx);
}

#[test]
fn rejects_fee_at_max_lock_time_ceiling() {
    let tx = Tx::with(u32::MAX, vec![pay(90_000), fee(2_560_001_060)]);
    rejected(&tx, &tx);
}

// ---------------------------------------------------------------- variant: lock time

#[test]
fn rejects_lock_time_one_below_epoch() {
    // Borrow in subtract_32: elapsed would be negative.
    let tx = Tx::with(EPOCH - 1, vec![pay(90_000)]);
    rejected(&tx, &tx);
}

#[test]
fn rejects_lock_time_at_bare_time_threshold() {
    let tx = Tx::with(500_000_000, vec![pay(90_000)]);
    rejected(&tx, &tx);
}

#[test]
fn rejects_zero_lock_time() {
    let tx = Tx::with(0, vec![pay(90_000)]);
    rejected(&tx, &tx);
}

#[test]
fn rejects_height_lock_below_time_threshold() {
    // Raw locktime below 500000000 is a height lock; effective absolute time is zero.
    let tx = Tx::with(499_999_999, vec![pay(90_000)]);
    rejected(&tx, &tx);
}

#[test]
fn rejects_large_lock_time_when_all_inputs_final() {
    // All sequences final: effective absolute lock time is zero, so t - EPOCH borrows.
    let mut tx = Tx::with(EPOCH + 5_000, vec![pay(90_000)]);
    tx.sequence = 0xffffffff;
    rejected(&tx, &tx);
}

// ---------------------------------------------------------------- variant: output0

#[test]
fn rejects_missing_output0() {
    // Signature is valid (sig_all over this transaction); only the output0 rule can reject.
    let tx = Tx::with(EPOCH, vec![]);
    rejected(&tx, &tx);
}

#[test]
fn rejects_wrong_deployed_key_for_variant() {
    let tx = Tx::with(EPOCH, vec![pay(90_000)]);
    let src = variant();
    let e = evaluate(&src, &[("SIGNER", DEPLOYED_KEY)], SIG1, &tx, &tx)
        .expect_err("signature by fixture key 1 must not verify for the deployed key");
    assert_eq!(e.stage, "execution", "unexpected failure stage: {}", e.message);
}
