mod common;

use common::{Env, Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::elements::{SurjectionProof, Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Key A: the x-only generator point, which is test secret 1.
const KEY_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
/// Key C from the sample key list, used to change the tap environment.
const KEY_C_HEX: &str = "f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9";

/// The digest from the specification, assembled from native jets and transaction fields
/// without calling the contract. `tx` is the transaction the signature commits to.
fn expected(env: &Env, tx: &Tx) -> [u8; 32] {
    let mut bytes = Vec::new();
    bytes.extend(env.jet("genesis_block_hash")); // G
    bytes.extend(env.jet("genesis_block_hash")); // G
    bytes.extend(tx.version.to_be_bytes()); // BE32(V)
    bytes.extend(tx.locktime.to_be_bytes()); // BE32(L), raw lock_time
    bytes.extend(env.jet("tap_env_hash")); // E
    bytes.extend(env.jet("current_sequence")); // BE32(current_sequence)
    match env.jet_option("current_annex_hash") {
        None => bytes.push(0),
        Some(hash) => {
            bytes.push(1);
            bytes.extend(hash);
        }
    }
    bytes.extend(env.jet_at("input_utxo_hash", tx.index as u32).unwrap());
    bytes.extend(env.jet("outputs_hash"));
    bytes.extend(env.jet("issuances_hash"));
    bytes.extend(env.jet("output_surjection_proofs_hash"));
    sha256(&bytes)
}

/// Signs the digest of `signed` with `witness` (for example "@MSG1") and executes `exec`.
fn signed_for(signed: Tx, exec: Tx, witness: &str) -> Spend<'static> {
    let digest_tx = signed.clone();
    Spend::new(SOURCE)
        .witness("SIG", witness)
        .signed_tx(signed)
        .tx(exec)
        .message(move |env| expected(env, &digest_tx))
}

/// Signs and executes the same transaction with key A.
fn valid(tx: Tx) -> Spend<'static> {
    signed_for(tx.clone(), tx, "@MSG1")
}

fn two_inputs() -> Tx {
    let second = Input { txid: [0x0b; 32], amount: 50_000, ..Default::default() };
    Tx { inputs: vec![Input::default(), second], ..Default::default() }
}

fn with_annex(mut tx: Tx, annex: Vec<u8>) -> Tx {
    tx.inputs[0].annex = Some(annex);
    tx
}

fn set_confidential(tx: &mut Transaction, fill: u8) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let point = |prefix: &str| hex::decode(format!("{prefix}{x}")).unwrap();
    tx.output[0].asset = confidential::Asset::from_commitment(&point("0a")).unwrap();
    tx.output[0].value = confidential::Value::from_commitment(&point("08")).unwrap();
    tx.output[0].nonce = confidential::Nonce::from_commitment(&point("02")).unwrap();
    let proof = [vec![1, 0, 1], vec![fill; 64]].concat();
    tx.output[0].witness.surjection_proof = SurjectionProof::from_slice(&proof).unwrap();
}

fn confidential_fill_11(tx: &mut Transaction, _utxos: &mut Vec<ElementsUtxo>) {
    set_confidential(tx, 0x11);
}

fn confidential_fill_22(tx: &mut Transaction, _utxos: &mut Vec<ElementsUtxo>) {
    set_confidential(tx, 0x22);
}

// ---- The key and the acceptance path ----

#[test]
fn key_a_is_test_secret_one() {
    assert_eq!(common::pubkey(1), KEY_A);
}

#[test]
fn key_a_signature_over_digest_accepts() {
    valid(Tx::default()).accepts();
}

#[test]
fn accepts_with_annex_present() {
    valid(with_annex(Tx::default(), vec![1, 2, 3])).accepts();
}

#[test]
fn accepts_when_current_outpoint_changes() {
    // The outpoint is not in the digest, so a signature over the original spend is reused.
    let base = Tx::default();
    let mut moved = base.clone();
    moved.inputs[0].txid = [9; 32];
    moved.inputs[0].vout = 3;
    signed_for(base, moved, "@MSG1").accepts();
}

#[test]
fn accepts_when_other_input_outpoint_and_utxo_change() {
    // Only the current input's UTXO hash is committed; other inputs are not.
    let base = two_inputs();
    let mut changed = base.clone();
    changed.inputs[1].txid = [0x0c; 32];
    changed.inputs[1].amount = 1;
    signed_for(base, changed, "@MSG1").accepts();
}

#[test]
fn accepts_on_identical_input_at_other_index() {
    // Same sequence and UTXO at index 0 and 1: the digest is reusable across the two inputs.
    let base = two_inputs();
    let mut same = base.clone();
    same.inputs[1].amount = 100_000;
    same.index = 1;
    signed_for(
        Tx { index: 0, ..same.clone() },
        same,
        "@MSG1",
    )
    .accepts();
}

#[test]
fn index_selects_the_current_utxo() {
    let at_one = Tx { index: 1, ..two_inputs() };
    valid(at_one.clone()).accepts();
    // Signed at index 1 (utxo 50_000), executed at index 0 (utxo 100_000): different digest.
    signed_for(at_one.clone(), Tx { index: 0, ..at_one }, "@MSG1").rejects();
}

// ---- Authorization failures ----

#[test]
fn other_key_signature_rejects() {
    signed_for(Tx::default(), Tx::default(), "@MSG2").rejects();
}

#[test]
fn invalid_signature_rejects() {
    Spend::new(SOURCE).witness("SIG", "@INVALID").rejects();
}

#[test]
fn full_transaction_sighash_signature_rejects() {
    // The contract signs its own digest, not sig_all_hash.
    Spend::new(SOURCE).witness("SIG", "@SIG1").rejects();
}

#[test]
fn signature_over_other_message_rejects() {
    Spend::new(SOURCE)
        .witness("SIG", "@MSG1")
        .message(|_| sha256(b"not the digest"))
        .rejects();
}

#[test]
fn missing_witness_stops_at_satisfaction() {
    let failure = Spend::new(SOURCE).run().expect_err("missing SIG must not run");
    assert_eq!(failure.stage, "satisfaction", "{}", failure.message);
}

// ---- Commitments: each change to a retained field must invalidate the signature ----

#[test]
fn rejects_when_sequence_changes() {
    let base = Tx::default();
    let mut changed = base.clone();
    changed.inputs[0].sequence = 0xffff_fffd;
    signed_for(base, changed, "@MSG1").rejects();
}

#[test]
fn rejects_when_lock_time_changes() {
    let base = Tx::default();
    signed_for(base.clone(), Tx { locktime: 500, ..base }, "@MSG1").rejects();
}

#[test]
fn rejects_when_version_changes() {
    let base = Tx::default();
    signed_for(base.clone(), Tx { version: 1, ..base }, "@MSG1").rejects();
}

#[test]
fn rejects_when_genesis_changes() {
    let base = Tx::default();
    signed_for(base.clone(), Tx { genesis: [7; 32], ..base }, "@MSG1").rejects();
}

#[test]
fn rejects_when_internal_key_changes() {
    // E commits to the internal key of the executing leaf.
    let base = Tx::default();
    signed_for(base.clone(), Tx { internal_key: KEY_C_HEX, ..base }, "@MSG1").rejects();
}

#[test]
fn rejects_when_current_utxo_amount_changes() {
    let base = Tx::default();
    let mut changed = base.clone();
    changed.inputs[0].amount = 100_001;
    signed_for(base, changed, "@MSG1").rejects();
}

#[test]
fn rejects_when_current_utxo_script_changes() {
    let base = Tx::default();
    let mut changed = base.clone();
    changed.inputs[0].script = vec![0x52];
    signed_for(base, changed, "@MSG1").rejects();
}

#[test]
fn rejects_when_outputs_change() {
    let base = Tx::default();
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    signed_for(base, changed, "@MSG1").rejects();
}

#[test]
fn rejects_when_surjection_proof_changes() {
    let base = Tx { edit: Some(confidential_fill_11), ..Default::default() };
    let changed = Tx { edit: Some(confidential_fill_22), ..Default::default() };
    valid(base.clone()).accepts();
    signed_for(base, changed, "@MSG1").rejects();
}

#[test]
fn rejects_when_issuance_changes() {
    let base = Tx::default();
    let mut changed = base.clone();
    changed.inputs[0].issuance = Some(5);
    signed_for(base, changed, "@MSG1").rejects();
}

#[test]
fn rejects_when_an_input_is_added() {
    // Adding an input changes issuances_hash even though nothing is issued.
    let base = Tx::default();
    signed_for(base, two_inputs(), "@MSG1").rejects();
}

#[test]
fn rejects_when_annex_is_added() {
    let base = Tx::default();
    signed_for(base.clone(), with_annex(base, vec![1, 2, 3]), "@MSG1").rejects();
}

#[test]
fn rejects_when_annex_content_changes() {
    let base = with_annex(Tx::default(), vec![1, 2, 3]);
    signed_for(base.clone(), with_annex(base, vec![1, 2, 4]), "@MSG1").rejects();
}
