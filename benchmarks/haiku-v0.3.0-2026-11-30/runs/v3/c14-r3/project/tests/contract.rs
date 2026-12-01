mod common;
use common::{Env, Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::elements::{SurjectionProof, Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");
/// Secret key 2 (x-only), used as a wrong signer.
const KEY_B: &str = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

/// Independent expected digest, built from native jets and the transaction fields:
/// H(G || G || BE32(V) || BE32(L) || E || input_hash(i) || input_utxo_hash(i)
///   || outputs_hash || issuances_hash || output_surjection_proofs_hash).
/// Fields are read from the signed transaction `base`, as the fixture computes it from its env.
fn digest_of(base: &Tx) -> Box<dyn Fn(&Env) -> [u8; 32]> {
    let (version, locktime, genesis, index) =
        (base.version, base.locktime, base.genesis, base.index as u32);
    Box::new(move |env: &Env| {
        let mut bytes: Vec<u8> = Vec::new();
        bytes.extend(genesis);
        bytes.extend(genesis);
        bytes.extend(version.to_be_bytes());
        bytes.extend(locktime.to_be_bytes());
        bytes.extend(env.jet("tap_env_hash"));
        bytes.extend(env.jet_at("input_hash", index).expect("input exists"));
        bytes.extend(env.jet_at("input_utxo_hash", index).expect("input utxo exists"));
        bytes.extend(env.jet("outputs_hash"));
        bytes.extend(env.jet("issuances_hash"));
        bytes.extend(env.jet("output_surjection_proofs_hash"));
        sha256(&bytes)
    })
}

/// Signature by key A (`@MSG1`) over the custom digest of `base`, executed in `exec`.
fn signed_over(base: Tx, exec: Tx) -> Spend<'static> {
    let digest = digest_of(&base);
    Spend::new(SOURCE)
        .witness("SIG", "@MSG1")
        .message(digest)
        .signed_tx(base)
        .tx(exec)
}

/// Same transaction for signing and execution.
fn accepted(tx: Tx) -> Spend<'static> {
    signed_over(tx.clone(), tx)
}

fn base() -> Tx {
    Tx::default()
}

fn two_inputs(index: usize) -> Tx {
    Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], amount: 7, ..Default::default() }],
        index,
        ..Default::default()
    }
}

fn set_confidential(tx: &mut Transaction, proof: u8) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let point = |prefix: &str| hex::decode(format!("{prefix}{x}")).unwrap();
    tx.output[0].asset = confidential::Asset::from_commitment(&point("0a")).unwrap();
    tx.output[0].value = confidential::Value::from_commitment(&point("08")).unwrap();
    tx.output[0].nonce = confidential::Nonce::from_commitment(&point("02")).unwrap();
    let proof_bytes = [vec![1, 0, 1], vec![proof; 64]].concat();
    tx.output[0].witness.surjection_proof = SurjectionProof::from_slice(&proof_bytes).unwrap();
}
fn confidential_a(tx: &mut Transaction, _: &mut Vec<ElementsUtxo>) {
    set_confidential(tx, 0x11);
}
fn confidential_b(tx: &mut Transaction, _: &mut Vec<ElementsUtxo>) {
    set_confidential(tx, 0x22);
}

// ---------- acceptance ----------

#[test]
fn accepts_default_transaction() {
    accepted(base()).accepts();
}

#[test]
fn accepts_with_locktime_and_nonfinal_sequence() {
    accepted(Tx { locktime: 800_000, ..base() }).accepts();
}

#[test]
fn accepts_with_timestamp_locktime() {
    accepted(Tx { locktime: 1_800_000_000, ..base() }).accepts();
}

#[test]
fn accepts_changed_outputs_when_signed() {
    let tx = Tx {
        version: 1,
        outputs: vec![
            Output { amount: 50_000, script: vec![0x53], ..Default::default() },
            Output::fee(2_000),
        ],
        ..base()
    };
    accepted(tx).accepts();
}

#[test]
fn accepts_second_input_when_signed() {
    accepted(two_inputs(1)).accepts();
}

#[test]
fn accepts_confidential_output_when_signed() {
    accepted(Tx { edit: Some(confidential_a), ..base() }).accepts();
}

/// Documents the literal consequence of the specification: other inputs' outpoints are not
/// committed (input_utxo_hash covers only the current input; issuances_hash covers issuance
/// data only), so changing another input's outpoint still verifies.
#[test]
fn other_input_outpoint_is_not_committed() {
    let mut changed = two_inputs(0);
    changed.inputs[1].txid = [0x55; 32];
    signed_over(two_inputs(0), changed).accepts();
}

// ---------- signature checks ----------

#[test]
fn rejects_standard_sig_all_signature() {
    accepted(base()).witness("SIG", "@SIG1").rejects();
}

#[test]
fn rejects_invalid_signature() {
    accepted(base()).witness("SIG", "@INVALID").rejects();
}

#[test]
fn rejects_signature_by_other_key() {
    accepted(base()).witness("SIG", "@MSG2").rejects();
    accepted(base()).witness("SIG", "@MSG3").rejects();
}

#[test]
fn missing_witness_fails_at_satisfaction() {
    let failure = Spend::new(SOURCE).run().expect_err("no witness supplied");
    assert_eq!(failure.stage, "satisfaction", "{}", failure.message);
}

// ---------- commitments: each committed field must invalidate the signature ----------

#[test]
fn rejects_version_change() {
    signed_over(base(), Tx { version: 1, ..base() }).rejects();
}

#[test]
fn rejects_locktime_change() {
    signed_over(base(), Tx { locktime: 1, ..base() }).rejects();
}

#[test]
fn rejects_genesis_change() {
    signed_over(base(), Tx { genesis: [1; 32], ..base() }).rejects();
}

#[test]
fn rejects_internal_key_change() {
    signed_over(base(), Tx { internal_key: KEY_B, ..base() }).rejects();
}

#[test]
fn rejects_output_amount_change() {
    let tx = Tx { outputs: vec![Output { amount: 98_999, ..Default::default() }, Output::fee(1_001)], ..base() };
    signed_over(base(), tx).rejects();
}

#[test]
fn rejects_output_script_change() {
    let tx = Tx { outputs: vec![Output { script: vec![0x53], ..Default::default() }, Output::fee(1_000)], ..base() };
    signed_over(base(), tx).rejects();
}

#[test]
fn rejects_added_ordinary_input() {
    // The all-input issuances hash includes absence markers, so an ordinary extra input is rejected.
    let tx = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..base()
    };
    signed_over(base(), tx).rejects();
}

#[test]
fn rejects_executing_a_different_input() {
    signed_over(two_inputs(0), two_inputs(1)).rejects();
}

#[test]
fn rejects_current_sequence_change() {
    let mut tx = base();
    tx.inputs[0].sequence = 0xffff_fffd;
    signed_over(base(), tx).rejects();
}

#[test]
fn rejects_current_amount_change() {
    let mut tx = base();
    tx.inputs[0].amount = 99_999;
    signed_over(base(), tx).rejects();
}

#[test]
fn rejects_current_script_change() {
    let mut tx = base();
    tx.inputs[0].script = vec![0x52];
    signed_over(base(), tx).rejects();
}

#[test]
fn rejects_current_annex_added() {
    let mut tx = base();
    tx.inputs[0].annex = Some(vec![0xab]);
    signed_over(base(), tx).rejects();
}

#[test]
fn rejects_current_issuance_added() {
    let mut tx = base();
    tx.inputs[0].issuance = Some(5);
    signed_over(base(), tx).rejects();
}

#[test]
fn rejects_surjection_proof_change() {
    let signed = Tx { edit: Some(confidential_a), ..base() };
    let executed = Tx { edit: Some(confidential_b), ..base() };
    signed_over(signed, executed).rejects();
}
