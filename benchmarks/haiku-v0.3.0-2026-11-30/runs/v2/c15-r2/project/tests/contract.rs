mod common;
use common::{Env, Input, Output, Spend, Tx, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");
/// Secret key 2 (x-only), deliberately not key A.
const KEY_B: &str = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

/// Independent reconstruction of the specified digest, from native jets only:
/// H(G || G || BE32(V) || BE32(L) || E || BE32(seq) || annex_enc || input_utxo_hash(i)
///   || outputs_hash || issuances_hash || output_surjection_proofs_hash)
fn digest(env: &Env) -> [u8; 32] {
    let index = u32::from_be_bytes(env.jet("current_index").try_into().unwrap());
    let mut bytes = Vec::new();
    bytes.extend(env.jet("genesis_block_hash"));
    bytes.extend(env.jet("genesis_block_hash"));
    bytes.extend(env.jet("version"));
    bytes.extend(env.jet("lock_time"));
    bytes.extend(env.jet("tap_env_hash"));
    bytes.extend(env.jet("current_sequence"));
    match env.jet_option("current_annex_hash") {
        None => bytes.push(0),
        Some(hash) => {
            bytes.push(1);
            bytes.extend(hash);
        }
    }
    bytes.extend(env.jet_at("input_utxo_hash", index).unwrap());
    bytes.extend(env.jet("outputs_hash"));
    bytes.extend(env.jet("issuances_hash"));
    bytes.extend(env.jet("output_surjection_proofs_hash"));
    sha256(&bytes)
}

/// Signs the digest with key A (test secret 1, the generator point) via `@MSG1`.
fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("SIG", "@MSG1").message(digest)
}

/// Two inputs; the second differs from the default in outpoint and amount.
fn two_inputs(index: usize) -> Tx {
    Tx {
        index,
        inputs: vec![
            Input::default(),
            Input { txid: [0x0b; 32], amount: 50_000, ..Default::default() },
        ],
        ..Default::default()
    }
}

// ---------------- acceptance ----------------

#[test]
fn accepts_valid_signature_over_digest() {
    spend().accepts();
}

#[test]
fn accepts_other_transaction_shapes_when_signed_for_them() {
    spend().tx(Tx::sequence(5)).accepts();
    spend().tx(Tx::locktime(700_000)).accepts();
    spend().tx(Tx { version: 3, ..Default::default() }).accepts();
}

#[test]
fn accepts_at_nonzero_input_index() {
    spend().tx(two_inputs(1)).accepts();
}

#[test]
fn accepts_when_current_outpoint_differs() {
    // The outpoint is not hashed, so the same signature is valid for a different outpoint.
    let moved = Tx {
        inputs: vec![Input { txid: [9; 32], vout: 3, ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(moved).accepts();
}

#[test]
fn accepts_when_other_input_changes_uncommitted_fields() {
    // Other inputs' outpoints, sequences, annexes, assets, amounts and scripts are not in the digest.
    let base = two_inputs(0);
    let mut changed = base.clone();
    changed.inputs[1].txid = [7; 32];
    changed.inputs[1].vout = 9;
    changed.inputs[1].sequence = 0;
    changed.inputs[1].asset = [5; 32];
    changed.inputs[1].amount = 1;
    changed.inputs[1].script = vec![0x53];
    changed.inputs[1].annex = Some(vec![4, 4]);
    spend().signed_tx(base).tx(changed).accepts();
}

#[test]
fn accepts_present_annex_when_signed_with_same_annex() {
    let tx = Tx {
        inputs: vec![Input { annex: Some(vec![1, 2, 3]), ..Default::default() }],
        ..Default::default()
    };
    spend().tx(tx).accepts();
}

#[test]
fn accepts_empty_annex_as_present_when_signed_for_it() {
    let tx = Tx {
        inputs: vec![Input { annex: Some(vec![]), ..Default::default() }],
        ..Default::default()
    };
    spend().tx(tx).accepts();
}

// ---------------- signature rejection ----------------

#[test]
fn rejects_signature_from_other_key() {
    spend().witness("SIG", "@MSG2").rejects();
}

#[test]
fn rejects_invalid_signature() {
    spend().witness("SIG", "@INVALID").rejects();
}

#[test]
fn rejects_key_a_signature_over_sig_all_hash_instead_of_digest() {
    spend().witness("SIG", "@SIG1").rejects();
}

// ---------------- committed fields: each change must reject ----------------

#[test]
fn rejects_changed_sequence_of_current_input() {
    spend().signed_tx(Tx::default()).tx(Tx::sequence(0)).rejects();
}

#[test]
fn rejects_changed_locktime() {
    spend().signed_tx(Tx::default()).tx(Tx::locktime(1)).rejects();
}

#[test]
fn rejects_changed_version() {
    spend().signed_tx(Tx::default()).tx(Tx { version: 1, ..Default::default() }).rejects();
}

#[test]
fn rejects_changed_genesis_block_hash() {
    spend().signed_tx(Tx::default()).tx(Tx { genesis: [1; 32], ..Default::default() }).rejects();
}

#[test]
fn rejects_changed_internal_key_in_tap_env() {
    spend().signed_tx(Tx::default()).tx(Tx { internal_key: KEY_B, ..Default::default() }).rejects();
}

#[test]
fn rejects_changed_current_amount() {
    let tx = Tx { inputs: vec![Input { amount: 99_999, ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_changed_current_asset() {
    let tx = Tx { inputs: vec![Input { asset: [2; 32], ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_changed_current_script() {
    let tx = Tx { inputs: vec![Input { script: vec![0x52], ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_changed_output_amount() {
    let tx = Tx {
        outputs: vec![Output { amount: 98_999, ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_changed_output_script() {
    let tx = Tx {
        outputs: vec![Output { script: vec![0x53], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_added_output() {
    let tx = Tx {
        outputs: vec![Output::default(), Output::fee(1_000), Output { amount: 1, script: vec![0x54], ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

// Not covered: changing output_surjection_proofs_hash. No non-default SurjectionProof byte
// encoding could be constructed offline, so this case is untested (see report).

#[test]
fn rejects_annex_added_to_current_input() {
    let tx = Tx {
        inputs: vec![Input { annex: Some(vec![1]), ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_changed_annex_contents() {
    let annexed = |annex: Vec<u8>| Tx {
        inputs: vec![Input { annex: Some(annex), ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(annexed(vec![1, 2, 3])).tx(annexed(vec![1, 2, 4])).rejects();
}

#[test]
fn rejects_annex_removed_from_current_input() {
    let annexed = Tx {
        inputs: vec![Input { annex: Some(vec![1, 2, 3]), ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(annexed).tx(Tx::default()).rejects();
}

#[test]
fn rejects_issuance_added_to_current_input() {
    let tx = Tx {
        inputs: vec![Input { issuance: Some(1), ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn rejects_issuance_added_to_other_input() {
    // issuances_hash covers every input, so reusing the signature with another input's issuance fails.
    let mut tx = two_inputs(0);
    tx.inputs[1].issuance = Some(5);
    spend().signed_tx(two_inputs(0)).tx(tx).rejects();
}

#[test]
fn rejects_added_input_even_without_issuance() {
    // The absence marker for the new input changes issuances_hash.
    spend().signed_tx(Tx::default()).tx(two_inputs(0)).rejects();
}
