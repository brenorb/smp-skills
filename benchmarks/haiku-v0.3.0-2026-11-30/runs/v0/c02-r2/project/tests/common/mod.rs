//! Offline execution helper for the single-key contract (adapted from the bundled fixture
//! to the SimplicityHL 0.9 API exposed by smplx-std 0.3.0). It holds no policy expectations.
#![allow(dead_code)]
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::{bitcoin::secp256k1, BitMachine};
use simplex::simplicityhl::{Arguments, CompiledProgram, WitnessValues};
use simplex_contract::artifacts::contract::derived_contract::ContractWitness;
use std::sync::Arc;

/// Deterministic test-only keys: secret scalar = n for n in 1..=8.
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

/// The 32-byte x-only public key of fixture key `index` (1..=8).
pub fn xonly(index: usize) -> [u8; 32] {
    assert!((1..=8).contains(&index), "fixture key index must be 1 through 8");
    keys()[index - 1].x_only_public_key().0.serialize()
}

/// SHA256 of fixture key `index`'s 32-byte x-only encoding, as 0x-prefixed hex.
pub fn pubkey_hash(index: usize) -> String {
    let key = xonly(index);
    format!("0x{}", elements::hashes::sha256::Hash::hash(&key))
}

/// Which signature the spender supplies.
#[derive(Clone, Copy, Debug)]
pub enum Sig {
    /// BIP340 signature by fixture key `n` over the real transaction digest.
    By(usize),
    /// All-zero 64-byte value.
    Zero,
}

/// Spender-supplied witness for the contract.
#[derive(Clone, Copy, Debug)]
pub struct Witness {
    pub public_key: [u8; 32],
    pub signature: Sig,
}

/// Transaction fields that influence the execution environment.
#[derive(Clone, Copy, Debug)]
pub struct Tx {
    pub locktime: u32,
    pub sequence: u32,
    pub version: u32,
    /// Signs the digest first, then changes an output value before execution.
    pub mutate_output_after_signing: bool,
}
impl Default for Tx {
    fn default() -> Self {
        Self {
            locktime: 0,
            sequence: 0xfffffffe,
            version: 2,
            mutate_output_after_signing: false,
        }
    }
}

fn environment(
    cmr: simplex::simplicityhl::simplicity::Cmr,
    tx: &Tx,
    mutated: bool,
) -> ElementsEnv<Arc<elements::Transaction>> {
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
    let mut control = vec![0xbe];
    control.extend(
        hex::decode("50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0").unwrap(),
    );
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

/// Compile `source`, satisfy it with `witness`, and execute it against `tx`.
/// `Ok(())` means the program accepted; `Err` carries the failing stage as a prefix.
pub fn evaluate(source: &str, witness: Witness, tx: Tx) -> Result<(), String> {
    let program = CompiledProgram::new(
        source,
        Arguments::default(),
        false,
        Box::new(ElementsJetHinter),
    )
    .map_err(|e| format!("compilation: {e}"))?;
    let cmr = program.commit().cmr();

    let secp = secp256k1::Secp256k1::new();
    let signing_env = environment(cmr, &tx, false);
    let digest = signing_env.c_tx_env().sighash_all().to_byte_array();
    let message = secp256k1::Message::from_digest(digest);
    let signature = match witness.signature {
        Sig::By(n) => {
            let key = &keys()[n - 1];
            secp.sign_schnorr_no_aux_rand(&message, key).serialize().to_vec()
        }
        Sig::Zero => vec![0u8; 64],
    };
    let signature: [u8; 64] = signature.try_into().unwrap();

    let values = ContractWitness {
        public_key: witness.public_key,
        signature,
    };
    let satisfied = program
        .satisfy(WitnessValues::from(values))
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
