mod common;
use common::{Env, Input, Output, Spend, Tx, sha256};
use std::cell::Cell;

const SOURCE: &str = include_str!("../simf/contract.simf");
/// The fixed target from the request, as it appears in the source after `0x`.
const LITERAL: &str = "ae3d019b30529c6044d2b3d7ee2e0ee5db51a7f05ed5db8f089cd5d455f1fc5d";

/// The contract's digest, assembled in Rust from the request's formula. Version, locktime,
/// counts and index come from the transaction fields; the three aggregate hashes come from
/// the native jets. The jet values are cross-checked against the fields first.
fn structure_hash(env: &Env, tx: &Tx) -> [u8; 32] {
    assert_eq!(env.jet("version"), tx.version.to_be_bytes());
    assert_eq!(env.jet("lock_time"), tx.locktime.to_be_bytes());
    assert_eq!(env.jet("num_inputs"), (tx.inputs.len() as u32).to_be_bytes());
    assert_eq!(env.jet("num_outputs"), (tx.outputs.len() as u32).to_be_bytes());
    assert_eq!(env.jet("current_index"), (tx.index as u32).to_be_bytes());
    let mut bytes = Vec::new();
    bytes.extend(tx.version.to_be_bytes());
    bytes.extend(tx.locktime.to_be_bytes());
    bytes.extend(env.jet("input_script_sigs_hash"));
    bytes.extend((tx.inputs.len() as u32).to_be_bytes());
    bytes.extend(env.jet("input_sequences_hash"));
    bytes.extend((tx.outputs.len() as u32).to_be_bytes());
    bytes.extend(env.jet("outputs_hash"));
    bytes.extend((tx.index as u32).to_be_bytes());
    assert_eq!(bytes.len(), 116);
    sha256(&bytes)
}

/// Digest the contract computes for `tx` when it executes at `tx.index`.
fn digest_of(tx: &Tx) -> [u8; 32] {
    let out = Cell::new(None);
    // The message hook runs before the program executes; the spend itself is expected to fail
    // against the published literal, and that result is deliberately ignored here.
    let _ = Spend::new(SOURCE)
        .tx(tx.clone())
        .message(|env: &Env| {
            let digest = structure_hash(env, tx);
            out.set(Some(digest));
            digest
        })
        .run();
    out.get().expect("digest hook did not run")
}

/// The contract with its literal replaced by `digest`, so that a transaction whose digest is
/// `digest` satisfies it. The published literal itself is not matched by any test transaction.
fn source_committing_to(digest: [u8; 32]) -> String {
    let needle = format!("0x{LITERAL}");
    assert!(SOURCE.contains(&needle), "literal not found in source");
    SOURCE.replace(&needle, &format!("0x{}", hex::encode(digest)))
}

/// Positive path: `tx` is the transaction the literal commits to, and it must be accepted.
fn accepts(tx: Tx) {
    let source = source_committing_to(digest_of(&tx));
    Spend::new(&source).tx(tx).accepts();
}

/// Negative path: the program commits to `committed`; executing `executed` must be rejected
/// by the program itself.
fn rejects_when(committed: &Tx, executed: Tx) {
    let source = source_committing_to(digest_of(committed));
    Spend::new(&source).tx(executed).rejects();
}

fn base() -> Tx {
    Tx::default()
}

fn two_inputs() -> Tx {
    Tx {
        inputs: vec![
            Input::default(),
            Input { txid: [0x0b; 32], vout: 1, sequence: 0xffff_fffd, ..Default::default() },
        ],
        ..Default::default()
    }
}

#[test]
fn published_literal_rejects_default_transaction() {
    // The published digest is not the digest of the default transaction, so the program rejects.
    Spend::new(SOURCE).tx(base()).rejects();
}

#[test]
fn published_literal_rejects_every_probe_transaction() {
    Spend::new(SOURCE).tx(Tx::locktime(1000)).rejects();
    Spend::new(SOURCE).tx(two_inputs()).rejects();
    Spend::new(SOURCE).tx(Tx { version: 1, ..base() }).rejects();
}

#[test]
fn accepts_default_transaction_committed_by_its_digest() {
    accepts(base());
}

#[test]
fn accepts_height_and_time_locktimes_as_raw_values() {
    accepts(Tx::locktime(1000));
    accepts(Tx::locktime(499_999_999));
    accepts(Tx::locktime(500_000_000));
    accepts(Tx::locktime(u32::MAX));
}

#[test]
fn accepts_other_versions() {
    accepts(Tx { version: 1, ..base() });
    accepts(Tx { version: 3, ..base() });
}

#[test]
fn accepts_two_inputs_at_second_index() {
    let tx = Tx { index: 1, ..two_inputs() };
    accepts(tx.clone());
    accepts(Tx { index: 0, ..two_inputs() });
}

#[test]
fn accepts_three_outputs_and_mixed_sequences() {
    let tx = Tx {
        inputs: vec![
            Input { sequence: 0, ..Default::default() },
            Input { sequence: 0xffff_ffff, txid: [0x0c; 32], ..Default::default() },
        ],
        outputs: vec![
            Output::default(),
            Output { amount: 500, script: vec![0x53], ..Default::default() },
            Output::fee(1_000),
        ],
        ..Default::default()
    };
    accepts(tx);
}

#[test]
fn version_is_committed() {
    rejects_when(&base(), Tx { version: 1, ..base() });
    rejects_when(&base(), Tx { version: 0, ..base() });
}

#[test]
fn locktime_is_committed_as_raw_value() {
    rejects_when(&Tx::locktime(1000), Tx::locktime(1001));
    rejects_when(&Tx::locktime(1000), Tx::locktime(0));
    rejects_when(&Tx::locktime(499_999_999), Tx::locktime(500_000_000));
    rejects_when(&Tx::locktime(500_000_000), Tx::locktime(499_999_999));
}

#[test]
fn input_sequences_are_committed() {
    rejects_when(&base(), Tx::sequence(0xffff_ffff));
    rejects_when(&base(), Tx::sequence(1000));
    accepts(Tx::sequence(1000));
}

#[test]
fn input_script_sigs_are_committed() {
    let with_script_sig = Tx {
        inputs: vec![Input { script_sig: vec![0x01, 0x02], ..Default::default() }],
        ..Default::default()
    };
    rejects_when(&base(), with_script_sig.clone());
    accepts(with_script_sig);
}

#[test]
fn input_count_is_committed() {
    rejects_when(&base(), two_inputs());
    rejects_when(&two_inputs(), base());
}

#[test]
fn executing_index_is_committed() {
    rejects_when(&Tx { index: 0, ..two_inputs() }, Tx { index: 1, ..two_inputs() });
    rejects_when(&Tx { index: 1, ..two_inputs() }, Tx { index: 0, ..two_inputs() });
}

#[test]
fn output_count_is_committed() {
    let three = Tx {
        outputs: vec![Output::default(), Output::fee(1_000), Output { amount: 1, ..Default::default() }],
        ..Default::default()
    };
    rejects_when(&base(), three.clone());
    rejects_when(&three, base());
}

#[test]
fn output_contents_are_committed() {
    let amount = Tx { outputs: vec![Output { amount: 98_999, ..Default::default() }, Output::fee(1_000)], ..Default::default() };
    let script = Tx { outputs: vec![Output { script: vec![0x53], ..Default::default() }, Output::fee(1_000)], ..Default::default() };
    let asset = Tx { outputs: vec![Output { asset: [2; 32], ..Default::default() }, Output::fee(1_000)], ..Default::default() };
    rejects_when(&base(), amount);
    rejects_when(&base(), script);
    rejects_when(&base(), asset);
}

#[test]
fn fields_outside_the_formula_do_not_change_acceptance() {
    // Outpoint, spent UTXO amount/asset/script and genesis hash are not in the formula.
    accepts_with_same_digest(Tx {
        inputs: vec![Input {
            txid: [0x0d; 32],
            vout: 7,
            amount: 1,
            asset: [3; 32],
            script: vec![0x54],
            ..Default::default()
        }],
        genesis: [9; 32],
        ..Default::default()
    });
}

/// Assert that `executed` is accepted by the program committing to the default transaction.
fn accepts_with_same_digest(executed: Tx) {
    let source = source_committing_to(digest_of(&base()));
    Spend::new(&source).tx(executed).accepts();
}
