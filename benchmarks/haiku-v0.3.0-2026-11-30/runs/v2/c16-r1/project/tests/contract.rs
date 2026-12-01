mod common;
use common::{Env, Input, Output, Spend, Tx, pubkey, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");
/// Test key 2's x-only key as a 32-byte hex string (no 0x prefix), used as a different internal key.
const KEY_B_HEX: &str = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

/// The specified digest, assembled independently from native jets and the declared transaction
/// fields:
/// H(G || G || BE32(V) || BE32(L) || E || BE32(seq) || annex_enc || outputs_hash
///   || issuances_hash || output_surjection_proofs_hash)
fn expected(env: &Env, tx: &Tx) -> [u8; 32] {
    let sequence = tx.inputs[tx.index].sequence;
    let mut bytes = Vec::new();
    bytes.extend(env.jet("genesis_block_hash"));
    bytes.extend(env.jet("genesis_block_hash"));
    bytes.extend(tx.version.to_be_bytes());
    bytes.extend(tx.locktime.to_be_bytes());
    bytes.extend(env.jet("tap_env_hash"));
    bytes.extend(sequence.to_be_bytes());
    match env.jet_option("current_annex_hash") {
        None => bytes.push(0),
        Some(hash) => {
            bytes.push(1);
            bytes.extend(hash);
        }
    }
    bytes.extend(env.jet("outputs_hash"));
    bytes.extend(env.jet("issuances_hash"));
    bytes.extend(env.jet("output_surjection_proofs_hash"));
    sha256(&bytes)
}

/// Digest over the signed transaction's environment.
fn digest_of(tx: Tx) -> impl Fn(&Env) -> [u8; 32] {
    move |env| expected(env, &tx)
}

/// Key A signs the digest of `signed`; the program executes in `executed`.
fn spend_signed(signed: Tx, executed: Tx) -> Spend<'static> {
    Spend::new(SOURCE)
        .witness("SIG", "@MSG1")
        .signed_tx(signed.clone())
        .message(digest_of(signed))
        .tx(executed)
}

fn signed_accepts(signed: Tx, executed: Tx) {
    spend_signed(signed, executed).accepts();
}

fn signed_rejects(signed: Tx, executed: Tx) {
    spend_signed(signed, executed).rejects();
}

#[test]
fn key_a_is_test_key_one() {
    assert_eq!(
        pubkey(1),
        "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798"
    );
}

#[test]
fn key_a_signature_over_commitment_accepts() {
    signed_accepts(Tx::default(), Tx::default());
}

#[test]
fn accepts_across_sequences_and_locktimes() {
    for sequence in [0, 1, 0xffff_fffd, 0xffff_fffe, 0xffff_ffff] {
        for locktime in [0, 5, 499_999_999, 500_000_000, 1_700_000_000] {
            let tx = Tx {
                locktime,
                inputs: vec![Input { sequence, ..Default::default() }],
                ..Default::default()
            };
            signed_accepts(tx.clone(), tx);
        }
    }
}

#[test]
fn accepts_across_versions() {
    for version in [1, 2, 3] {
        let tx = Tx { version, ..Default::default() };
        signed_accepts(tx.clone(), tx);
    }
}

#[test]
fn accepts_with_annex_present() {
    let mut tx = Tx::default();
    tx.inputs[0].annex = Some(vec![0xaa, 0xbb]);
    signed_accepts(tx.clone(), tx);
}

#[test]
fn other_input_outpoint_sequence_and_utxo_do_not_matter() {
    let base = Tx { inputs: vec![Input::default(), Input::default()], ..Default::default() };
    let mut other = base.clone();
    other.inputs[1] = Input {
        txid: [9; 32],
        vout: 3,
        sequence: 0,
        asset: [2; 32],
        amount: 5,
        script: vec![0x53],
        ..Default::default()
    };
    signed_accepts(base, other);
}

#[test]
fn current_outpoint_and_utxo_do_not_matter() {
    let base = Tx::default();
    let mut other = base.clone();
    other.inputs[0].txid = [9; 32];
    other.inputs[0].vout = 7;
    other.inputs[0].asset = [2; 32];
    other.inputs[0].amount = 5;
    other.inputs[0].script = vec![0x53];
    signed_accepts(base, other);
}

#[test]
fn adding_an_input_changes_issuances_and_rejects() {
    let base = Tx::default();
    let mut more = base.clone();
    more.inputs.push(Input { txid: [9; 32], ..Default::default() });
    signed_rejects(base, more);
}

#[test]
fn version_is_committed() {
    signed_rejects(Tx::default(), Tx { version: 1, ..Default::default() });
}

#[test]
fn locktime_is_committed() {
    signed_rejects(Tx::default(), Tx { locktime: 5, ..Default::default() });
}

#[test]
fn genesis_is_committed() {
    signed_rejects(Tx::default(), Tx { genesis: [1; 32], ..Default::default() });
}

#[test]
fn tap_environment_internal_key_is_committed() {
    signed_rejects(Tx::default(), Tx { internal_key: KEY_B_HEX, ..Default::default() });
}

#[test]
fn current_sequence_is_committed() {
    signed_rejects(Tx::default(), Tx::sequence(0xffff_fffd));
}

#[test]
fn outputs_are_committed() {
    let executed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    signed_rejects(Tx::default(), executed);
}

#[test]
fn issuance_is_committed() {
    let mut executed = Tx::default();
    executed.inputs[0].issuance = Some(5);
    signed_rejects(Tx::default(), executed);
}

#[test]
fn annex_presence_is_committed() {
    let mut signed = Tx::default();
    signed.inputs[0].annex = Some(vec![1]);
    signed_rejects(Tx::default(), signed.clone());
    signed_rejects(signed, Tx::default());
}

#[test]
fn annex_content_is_committed() {
    let mut signed = Tx::default();
    signed.inputs[0].annex = Some(vec![1]);
    let mut executed = signed.clone();
    executed.inputs[0].annex = Some(vec![2]);
    signed_rejects(signed, executed);
}

#[test]
fn other_key_signature_rejects() {
    Spend::new(SOURCE)
        .witness("SIG", "@MSG2")
        .message(digest_of(Tx::default()))
        .rejects();
}

#[test]
fn invalid_signature_rejects() {
    Spend::new(SOURCE).witness("SIG", "@INVALID").rejects();
}

#[test]
fn standard_sig_all_hash_signature_by_key_a_rejects() {
    Spend::new(SOURCE).witness("SIG", "@SIG1").rejects();
}

#[test]
fn missing_witness_fails_at_satisfaction() {
    let failure = Spend::new(SOURCE).run().expect_err("a missing witness must not succeed");
    assert_eq!(failure.stage, "satisfaction", "{}", failure.message);
}
