//! Acceptance/rejection execution tests for the will-like vault (simf/contract.simf).
//! Keys: A (inheritance), B (cold), C (refresh). Witness PATH:
//!   Left(sig)          -> inheritance, sig by A
//!   Right(Left(sig))   -> cold spend,  sig by B
//!   Right(Right(sig))  -> refresh,     sig by C
mod common;
use common::{evaluate, evaluate_chain, Chain, Failure, Out, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Sample fixed keys. Fixture keys @PK1..@PK3 are the secrets 1..3 and match these literals
// (checked by `fixture_keys_match_literals`).
const KEY_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const KEY_B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const KEY_C: &str = "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9";

const ARGS: [(&str, &str); 3] = [("KEY_A", KEY_A), ("KEY_B", KEY_B), ("KEY_C", KEY_C)];

const INHERIT_A: &str = "Left(@SIG1)";
const INHERIT_B: &str = "Left(@SIG2)";
const COLD_B: &str = "Right(Left(@SIG2))";
const COLD_A: &str = "Right(Left(@SIG1))";
const REFRESH_C: &str = "Right(Right(@SIG3))";
const REFRESH_B: &str = "Right(Right(@SIG2))";
const INVALID_INHERIT: &str = "Left(@INVALID)";
const INVALID_COLD: &str = "Right(Left(@INVALID))";
const INVALID_REFRESH: &str = "Right(Right(@INVALID))";

/// Covenant script carried by the spent input and expected on refresh output 0.
const SCRIPT_S: &[u8] = &[0x51, 0x51];
const OTHER_SCRIPT: &[u8] = &[0x52];

fn run(tx: Tx, chain: &Chain, witness: &str) -> Result<(), Failure> {
    evaluate_chain(SOURCE, &ARGS, &[("PATH", witness)], tx, chain)
}

fn accept(result: Result<(), Failure>, what: &str) {
    if let Err(failure) = result {
        panic!("{what}: expected acceptance, got {failure:?}");
    }
}

fn reject(result: Result<(), Failure>, what: &str) {
    match result {
        Ok(()) => panic!("{what}: expected rejection, but the program accepted"),
        Err(failure) => assert_eq!(
            failure.stage, "execution",
            "{what}: rejected at unexpected stage: {failure:?}"
        ),
    }
}

fn lock_tx(sequence: u32) -> Tx {
    Tx {
        sequence,
        ..Tx::default()
    }
}

/// Refresh chain: input script S; output0 keeps S; output1 is an empty-script fee output.
fn refresh_chain() -> Chain {
    Chain {
        input_script: SCRIPT_S.to_vec(),
        outputs: vec![
            Out {
                script: SCRIPT_S.to_vec(),
                value: 50_000,
            },
            Out {
                script: Vec::new(),
                value: 1_000,
            },
        ],
    }
}

fn with_outputs(outputs: Vec<Out>) -> Chain {
    Chain {
        input_script: SCRIPT_S.to_vec(),
        outputs,
    }
}

fn fee(value: u64) -> Out {
    Out {
        script: Vec::new(),
        value,
    }
}

fn covenant(value: u64, script: &[u8]) -> Out {
    Out {
        script: script.to_vec(),
        value,
    }
}

#[test]
fn fixture_keys_match_literals() {
    assert_eq!(common::xonly_hex(1), KEY_A);
    assert_eq!(common::xonly_hex(2), KEY_B);
    assert_eq!(common::xonly_hex(3), KEY_C);
}

// ---------- Inheritance (key A) ----------

#[test]
fn inherit_accepts_exact_threshold() {
    accept(
        run(lock_tx(25920), &Chain::default(), INHERIT_A),
        "sequence = 25920",
    );
}

#[test]
fn inherit_accepts_above_threshold() {
    accept(
        run(lock_tx(65535), &Chain::default(), INHERIT_A),
        "sequence = 65535",
    );
}

#[test]
fn inherit_rejects_one_below_threshold() {
    reject(
        run(lock_tx(25919), &Chain::default(), INHERIT_A),
        "sequence = 25919",
    );
}

#[test]
fn inherit_rejects_zero_sequence() {
    reject(run(lock_tx(0), &Chain::default(), INHERIT_A), "sequence = 0");
}

#[test]
fn inherit_rejects_disable_bit() {
    reject(
        run(lock_tx(0x8000_0000 | 65535), &Chain::default(), INHERIT_A),
        "bit31 set with low16 65535",
    );
}

#[test]
fn inherit_rejects_default_final_sequence() {
    reject(
        run(Tx::default(), &Chain::default(), INHERIT_A),
        "default final sequence 0xfffffffe",
    );
}

#[test]
fn inherit_rejects_time_unit_bit() {
    reject(
        run(lock_tx(0x0040_0000 | 65535), &Chain::default(), INHERIT_A),
        "bit22 set with low16 65535",
    );
}

#[test]
fn inherit_rejects_version_one() {
    let tx = Tx {
        version: 1,
        ..lock_tx(25920)
    };
    reject(run(tx, &Chain::default(), INHERIT_A), "version 1");
}

#[test]
fn inherit_accepts_version_three() {
    let tx = Tx {
        version: 3,
        ..lock_tx(25920)
    };
    accept(run(tx, &Chain::default(), INHERIT_A), "version 3");
}

#[test]
fn inherit_ignores_other_input_lock() {
    // Current input is unlocked; another input carries a qualifying sequence.
    let tx = Tx {
        other_sequence: Some(65535),
        ..lock_tx(0)
    };
    reject(run(tx, &Chain::default(), INHERIT_A), "other input locked");
}

#[test]
fn inherit_rejects_key_b_signature() {
    reject(
        run(lock_tx(25920), &Chain::default(), INHERIT_B),
        "B-signature on inheritance branch",
    );
}

#[test]
fn inherit_rejects_invalid_signature() {
    reject(
        run(lock_tx(25920), &Chain::default(), INVALID_INHERIT),
        "invalid inheritance signature",
    );
}

#[test]
fn inherit_rejects_mutated_transaction() {
    let tx = Tx {
        mutate_output_after_signing: true,
        ..lock_tx(25920)
    };
    reject(run(tx, &Chain::default(), INHERIT_A), "output changed after signing");
}

// ---------- Cold spending (key B) ----------

#[test]
fn cold_accepts_unlocked_spend() {
    accept(
        run(Tx::default(), &Chain::default(), COLD_B),
        "cold, final sequence",
    );
}

#[test]
fn cold_accepts_version_one_zero_sequence() {
    let tx = Tx {
        version: 1,
        sequence: 0,
        ..Tx::default()
    };
    accept(run(tx, &Chain::default(), COLD_B), "cold, version 1, sequence 0");
}

#[test]
fn cold_rejects_key_a_signature() {
    reject(run(Tx::default(), &Chain::default(), COLD_A), "A-signature on cold branch");
}

#[test]
fn cold_rejects_invalid_signature() {
    reject(run(Tx::default(), &Chain::default(), INVALID_COLD), "invalid cold signature");
}

#[test]
fn cold_rejects_mutated_transaction() {
    let tx = Tx {
        mutate_output_after_signing: true,
        ..Tx::default()
    };
    reject(run(tx, &Chain::default(), COLD_B), "cold, output changed after signing");
}

// ---------- Refresh (key C, covenant + fee output) ----------

#[test]
fn refresh_accepts_unchanged_script_and_fee_output() {
    accept(
        run(Tx::default(), &refresh_chain(), REFRESH_C),
        "refresh, script kept, fee output",
    );
}

#[test]
fn refresh_accepts_any_amounts_and_fee_asset_value() {
    // No amount/asset preservation or fee cap: output0 value is free, output1 is any fee.
    let chain = with_outputs(vec![covenant(1, SCRIPT_S), fee(99_000)]);
    accept(run(Tx::default(), &chain, REFRESH_C), "refresh, changed amounts");
}

#[test]
fn refresh_does_not_need_timelock() {
    accept(
        run(lock_tx(0xfffffffe), &refresh_chain(), REFRESH_C),
        "refresh, final sequence",
    );
}

#[test]
fn refresh_rejects_changed_output0_script() {
    let chain = with_outputs(vec![covenant(50_000, OTHER_SCRIPT), fee(1_000)]);
    reject(run(Tx::default(), &chain, REFRESH_C), "output0 script changed");
}

#[test]
fn refresh_rejects_single_output() {
    let chain = with_outputs(vec![covenant(50_000, SCRIPT_S)]);
    reject(run(Tx::default(), &chain, REFRESH_C), "one output");
}

#[test]
fn refresh_rejects_three_outputs() {
    let chain = with_outputs(vec![covenant(50_000, SCRIPT_S), fee(1_000), fee(1)]);
    reject(run(Tx::default(), &chain, REFRESH_C), "three outputs");
}

#[test]
fn refresh_rejects_nonempty_output1_script() {
    let chain = with_outputs(vec![covenant(50_000, SCRIPT_S), covenant(1_000, OTHER_SCRIPT)]);
    reject(run(Tx::default(), &chain, REFRESH_C), "output1 has a script (not a fee output)");
}

#[test]
fn refresh_rejects_key_b_signature() {
    reject(run(Tx::default(), &refresh_chain(), REFRESH_B), "B-signature on refresh branch");
}

#[test]
fn refresh_rejects_invalid_signature() {
    reject(run(Tx::default(), &refresh_chain(), INVALID_REFRESH), "invalid refresh signature");
}

#[test]
fn refresh_rejects_mutated_transaction() {
    let tx = Tx {
        mutate_output_after_signing: true,
        ..Tx::default()
    };
    reject(run(tx, &refresh_chain(), REFRESH_C), "refresh, output changed after signing");
}
