//! Offline execution tests for the oracle-gated vault in `simf/contract.simf`.
//!
//! Harness modeled on the bundled fixture, extended so the oracle can sign a custom
//! 32-byte digest (the report digest) instead of only the native transaction sighash.
//! Keys: oracle A = pubkey of secret 1, owner B = pubkey of secret 2, and C = pubkey of
//! secret 3 as an unauthorized signer. These are the public, well-known test scalars,
//! used only inside these tests.

use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{bitcoin::secp256k1, BitMachine, Cmr};
use simplex::simplicityhl::types::{ResolvedType, TypeConstructible};
use simplex::simplicityhl::{
    Arguments, CompiledProgram, TemplateProgramWitness, Value, WitnessNameToValueMap, WitnessValues,
};
use std::{collections::HashMap, sync::Arc};

const SOURCE: &str = include_str!("../simf/contract.simf");
const ORACLE_KEY: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798"; // A
const OWNER_KEY: &str = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5"; // B
const STRANGER_KEY: &str = "f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9"; // C

/// Keypair for the test scalar `secret_byte` (1 = A, 2 = B, 3 = C).
fn keypair(secret_byte: u8) -> secp256k1::Keypair {
    let secp = secp256k1::Secp256k1::new();
    let mut bytes = [0u8; 32];
    bytes[31] = secret_byte;
    let secret = secp256k1::SecretKey::from_slice(&bytes).unwrap();
    secp256k1::Keypair::from_secret_key(&secp, &secret)
}

/// Report digest the contract expects: SHA256 over exactly BE32(height) || BE32(price).
fn report_digest(height: u32, price: u32) -> [u8; 32] {
    let mut preimage = Vec::with_capacity(8);
    preimage.extend_from_slice(&height.to_be_bytes());
    preimage.extend_from_slice(&price.to_be_bytes());
    elements::hashes::sha256::Hash::hash(&preimage).to_byte_array()
}

fn digest_of(preimage: &[u8]) -> [u8; 32] {
    elements::hashes::sha256::Hash::hash(preimage).to_byte_array()
}

#[derive(Clone, Copy, Debug)]
struct Tx {
    locktime: u32,
    sequence: u32,
    version: u32,
    mutate_output_after_signing: bool,
}

/// Non-final sequence so the locktime is effective.
fn tx(locktime: u32) -> Tx {
    Tx {
        locktime,
        sequence: 0xffff_fffe,
        version: 2,
        mutate_output_after_signing: false,
    }
}

#[derive(Clone, Copy)]
enum Sig<'a> {
    /// BIP340 over the native full-transaction sighash of this spend.
    Sighash(&'a secp256k1::Keypair),
    /// BIP340 over an arbitrary 32-byte digest.
    Digest(&'a secp256k1::Keypair, [u8; 32]),
    /// All-zero 64-byte signature.
    Invalid,
}

fn sign(sig: Sig, sighash: [u8; 32]) -> String {
    let secp = secp256k1::Secp256k1::new();
    match sig {
        Sig::Sighash(key) => format!(
            "0x{}",
            secp.sign_schnorr_no_aux_rand(&secp256k1::Message::from_digest(sighash), key)
        ),
        Sig::Digest(key, digest) => format!(
            "0x{}",
            secp.sign_schnorr_no_aux_rand(&secp256k1::Message::from_digest(digest), key)
        ),
        Sig::Invalid => format!("0x{}", "00".repeat(64)),
    }
}

fn environment(cmr: Cmr, tx: &Tx, mutated: bool) -> ElementsEnv<Arc<elements::Transaction>> {
    let input = elements::TxIn {
        sequence: elements::Sequence(tx.sequence),
        ..Default::default()
    };
    let utxo = ElementsUtxo {
        script_pubkey: elements::Script::new(),
        asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array([1; 32])),
        value: confidential::Value::Explicit(100_000),
    };
    let transaction = elements::Transaction {
        version: tx.version,
        lock_time: elements::LockTime::from_consensus(tx.locktime),
        input: vec![input],
        output: vec![elements::TxOut {
            asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array([1; 32])),
            value: confidential::Value::Explicit(if mutated { 99_998 } else { 99_999 }),
            ..Default::default()
        }],
    };
    // Taproot control block: leaf version 0xbe plus an internal key (any valid x-only key works).
    let mut control = vec![0xbe];
    control.extend(keypair(1).x_only_public_key().0.serialize());
    ElementsEnv::new(
        Arc::new(transaction),
        vec![utxo],
        0,
        cmr,
        elements::taproot::ControlBlock::from_slice(&control).unwrap(),
        None,
        elements::BlockHash::from_byte_array([0; 32]),
    )
}

/// Instantiate, sign, satisfy and execute. Errors carry a stage prefix.
fn run(tx: Tx, height: u32, price: u32, oracle: Sig, owner: Sig) -> Result<(), String> {
    let mut arguments: HashMap<TemplateProgramWitness, Value> = HashMap::new();
    for (name, text) in [("ORACLE", ORACLE_KEY), ("OWNER", OWNER_KEY)] {
        let value = Value::parse_from_str(&format!("0x{text}"), &ResolvedType::u256())
            .map_err(|e| format!("arguments: {e}"))?;
        arguments.insert(TemplateProgramWitness::parameter_from_str(name), value);
    }
    let program = CompiledProgram::new(
        SOURCE,
        Arguments::from_inner(Arc::new(arguments)),
        false,
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| format!("compilation: {e}"))?;
    let cmr = program.commit().cmr();

    let sighash = environment(cmr, &tx, false)
        .c_tx_env()
        .sighash_all()
        .to_byte_array();
    let texts = [
        ("REPORT_HEIGHT", height.to_string()),
        ("REPORT_PRICE", price.to_string()),
        ("ORACLE_SIG", sign(oracle, sighash)),
        ("OWNER_SIG", sign(owner, sighash)),
    ];

    let mut witnesses = HashMap::new();
    for (name, ty) in program.witness_types().iter() {
        let key: &str = name.as_ref();
        let text = texts
            .iter()
            .find(|(n, _)| *n == key)
            .map(|(_, t)| t.as_str())
            .ok_or_else(|| format!("witness: missing {key}"))?;
        let value = Value::parse_from_str(text, ty).map_err(|e| format!("witness-parsing: {e}"))?;
        witnesses.insert(name.clone(), value);
    }

    let satisfied = program
        .satisfy(WitnessValues::from_inner(Arc::new(witnesses)))
        .map_err(|e| format!("satisfaction: {e}"))?;
    let env = environment(cmr, &tx, tx.mutate_output_after_signing);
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

fn assert_accepted(result: Result<(), String>) {
    if let Err(error) = result {
        panic!("expected acceptance, got: {error}");
    }
}

/// Requires a policy rejection at execution, not a malformed witness or compile failure.
fn assert_rejected(result: Result<(), String>) {
    let error = result.expect_err("expected rejection, but the spend executed");
    assert!(
        error.starts_with("execution:"),
        "expected policy rejection at execution, got: {error}"
    );
}

#[test]
fn fixture_keys_match_requested_literals() {
    assert_eq!(keypair(1).x_only_public_key().0.to_string(), ORACLE_KEY);
    assert_eq!(keypair(2).x_only_public_key().0.to_string(), OWNER_KEY);
    assert_eq!(keypair(3).x_only_public_key().0.to_string(), STRANGER_KEY);
}

#[test]
fn digest_is_eight_byte_preimage_not_other_encodings() {
    // Sanity: the test digest matches a plain SHA256 over the 8 BE bytes.
    let mut expected = Vec::new();
    expected.extend_from_slice(&1000u32.to_be_bytes());
    expected.extend_from_slice(&100000u32.to_be_bytes());
    assert_eq!(report_digest(1000, 100000), digest_of(&expected));
    assert_ne!(report_digest(1000, 100000), digest_of(&[1000u32.to_le_bytes(), 100000u32.to_le_bytes()].concat()));
}

#[test]
fn accepts_minimum_boundaries() {
    let (oracle, owner) = (keypair(1), keypair(2));
    assert_accepted(run(
        tx(1000),
        1000,
        100000,
        Sig::Digest(&oracle, report_digest(1000, 100000)),
        Sig::Sighash(&owner),
    ));
}

#[test]
fn accepts_lock_above_report_height_and_higher_price() {
    let (oracle, owner) = (keypair(1), keypair(2));
    assert_accepted(run(
        tx(2500),
        1500,
        250000,
        Sig::Digest(&oracle, report_digest(1500, 250000)),
        Sig::Sighash(&owner),
    ));
}

#[test]
fn rejects_report_height_below_1000() {
    let (oracle, owner) = (keypair(1), keypair(2));
    assert_rejected(run(
        tx(5000),
        999,
        100000,
        Sig::Digest(&oracle, report_digest(999, 100000)),
        Sig::Sighash(&owner),
    ));
}

#[test]
fn rejects_price_below_100000() {
    let (oracle, owner) = (keypair(1), keypair(2));
    assert_rejected(run(
        tx(5000),
        1000,
        99999,
        Sig::Digest(&oracle, report_digest(1000, 99999)),
        Sig::Sighash(&owner),
    ));
}

#[test]
fn rejects_transaction_lock_below_report_height() {
    let (oracle, owner) = (keypair(1), keypair(2));
    assert_rejected(run(
        tx(1499),
        1500,
        100000,
        Sig::Digest(&oracle, report_digest(1500, 100000)),
        Sig::Sighash(&owner),
    ));
}

#[test]
fn rejects_final_sequence_even_with_high_locktime() {
    // Final sequence disables the effective lock: effective height is zero.
    let (oracle, owner) = (keypair(1), keypair(2));
    let mut final_tx = tx(5000);
    final_tx.sequence = 0xffff_ffff;
    assert_rejected(run(
        final_tx,
        1000,
        100000,
        Sig::Digest(&oracle, report_digest(1000, 100000)),
        Sig::Sighash(&owner),
    ));
}

#[test]
fn rejects_time_based_locktime_as_zero_height() {
    // Raw locktime >= 500000000 is a time lock; effective height is zero.
    let (oracle, owner) = (keypair(1), keypair(2));
    assert_rejected(run(
        tx(500_000_001),
        1000,
        100000,
        Sig::Digest(&oracle, report_digest(1000, 100000)),
        Sig::Sighash(&owner),
    ));
}

#[test]
fn rejects_oracle_signature_over_other_price() {
    let (oracle, owner) = (keypair(1), keypair(2));
    assert_rejected(run(
        tx(5000),
        1000,
        100000,
        Sig::Digest(&oracle, report_digest(1000, 100001)),
        Sig::Sighash(&owner),
    ));
}

#[test]
fn rejects_oracle_signature_over_other_height() {
    let (oracle, owner) = (keypair(1), keypair(2));
    assert_rejected(run(
        tx(5000),
        1000,
        100000,
        Sig::Digest(&oracle, report_digest(1001, 100000)),
        Sig::Sighash(&owner),
    ));
}

#[test]
fn rejects_oracle_signature_over_little_endian_preimage() {
    let (oracle, owner) = (keypair(1), keypair(2));
    let le = digest_of(&[1000u32.to_le_bytes(), 100000u32.to_le_bytes()].concat());
    assert_rejected(run(
        tx(5000),
        1000,
        100000,
        Sig::Digest(&oracle, le),
        Sig::Sighash(&owner),
    ));
}

#[test]
fn rejects_oracle_signature_over_extended_preimage() {
    // Nine bytes instead of exactly eight.
    let (oracle, owner) = (keypair(1), keypair(2));
    let mut extended = Vec::new();
    extended.extend_from_slice(&1000u32.to_be_bytes());
    extended.extend_from_slice(&100000u32.to_be_bytes());
    extended.push(0);
    assert_rejected(run(
        tx(5000),
        1000,
        100000,
        Sig::Digest(&oracle, digest_of(&extended)),
        Sig::Sighash(&owner),
    ));
}

#[test]
fn rejects_oracle_signature_by_non_oracle_key() {
    let owner = keypair(2);
    assert_rejected(run(
        tx(5000),
        1000,
        100000,
        Sig::Digest(&owner, report_digest(1000, 100000)),
        Sig::Sighash(&owner),
    ));
}

#[test]
fn rejects_invalid_oracle_signature() {
    let owner = keypair(2);
    assert_rejected(run(
        tx(5000),
        1000,
        100000,
        Sig::Invalid,
        Sig::Sighash(&owner),
    ));
}

#[test]
fn rejects_owner_signature_by_stranger() {
    let (oracle, stranger) = (keypair(1), keypair(3));
    assert_rejected(run(
        tx(5000),
        1000,
        100000,
        Sig::Digest(&oracle, report_digest(1000, 100000)),
        Sig::Sighash(&stranger),
    ));
}

#[test]
fn rejects_owner_signature_over_report_digest() {
    // Owner signs the oracle digest instead of the transaction sighash.
    let (oracle, owner) = (keypair(1), keypair(2));
    assert_rejected(run(
        tx(5000),
        1000,
        100000,
        Sig::Digest(&oracle, report_digest(1000, 100000)),
        Sig::Digest(&owner, report_digest(1000, 100000)),
    ));
}

#[test]
fn rejects_invalid_owner_signature() {
    let oracle = keypair(1);
    assert_rejected(run(
        tx(5000),
        1000,
        100000,
        Sig::Digest(&oracle, report_digest(1000, 100000)),
        Sig::Invalid,
    ));
}

#[test]
fn rejects_owner_signature_after_output_mutation() {
    // Owner signs the original transaction; the executing transaction differs.
    let (oracle, owner) = (keypair(1), keypair(2));
    let mut mutated = tx(5000);
    mutated.mutate_output_after_signing = true;
    assert_rejected(run(
        mutated,
        1000,
        100000,
        Sig::Digest(&oracle, report_digest(1000, 100000)),
        Sig::Sighash(&owner),
    ));
}
