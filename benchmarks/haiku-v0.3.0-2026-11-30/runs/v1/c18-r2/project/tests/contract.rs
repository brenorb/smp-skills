mod common;

use common::{evaluate, evaluate_digest, evaluate_zero_signature, Change, Tx, CONTRACT};

const NOT_THE_MESSAGE: [u8; 32] = [0x11; 32];

fn assert_rejected_in_execution(result: Result<(), common::Failure>, what: &str) {
    match result {
        Ok(()) => panic!("{what}: expected rejection but the spend was accepted"),
        Err(e) => assert_eq!(e.stage, "execution", "{what}: unexpected failure {e:?}"),
    }
}

// ---- runnable now: signatures that are not over the contract's message must reject ----

#[test]
fn key_a_signature_over_other_digest_is_rejected() {
    // Key A signs, but not the contract's message: the BIP340 check must fail.
    assert_rejected_in_execution(
        evaluate_digest(CONTRACT, Tx::default(), 1, NOT_THE_MESSAGE),
        "key A, other digest",
    );
}

#[test]
fn wrong_key_signature_over_other_digest_is_rejected() {
    assert_rejected_in_execution(
        evaluate_digest(CONTRACT, Tx::default(), 2, NOT_THE_MESSAGE),
        "key 2, other digest",
    );
}

#[test]
fn zeroed_signature_is_rejected() {
    assert_rejected_in_execution(evaluate_zero_signature(CONTRACT, Tx::default()), "zero signature");
}

#[test]
fn no_indexed_output_with_zero_signature_is_rejected() {
    // Sanity only: the signature is invalid too, so this does not isolate the output
    // unwrap. See the ignored output-existence test below.
    let tx = Tx {
        outputs: 0,
        ..Tx::default()
    };
    assert_rejected_in_execution(evaluate_zero_signature(CONTRACT, tx), "no output");
}

// ---- ignored: need the native message (cannot be read in this SDK) ----

#[test]
#[ignore = "needs the native contract message as a signing input; SimplicityHL main must be unit, so the value cannot be read out"]
fn key_a_signature_over_indexed_output_is_accepted() {
    evaluate(CONTRACT, Tx::default(), Change::None, 1).expect("valid spend must be accepted");
}

#[test]
#[ignore = "needs the native contract message as a signing input"]
fn wrong_key_signature_over_native_message_is_rejected() {
    assert_rejected_in_execution(
        evaluate(CONTRACT, Tx::default(), Change::None, 2),
        "key 2, native message",
    );
}

#[test]
#[ignore = "needs the native contract message as a signing input"]
fn other_output_change_after_signing_is_accepted() {
    let tx = Tx {
        outputs: 2,
        ..Tx::default()
    };
    evaluate(CONTRACT, tx, Change::OtherOutputValue, 1)
        .expect("output j != i must not be committed");
}

#[test]
#[ignore = "needs the native contract message as a signing input"]
fn indexed_output_value_change_is_rejected() {
    assert_rejected_in_execution(
        evaluate(CONTRACT, Tx::default(), Change::OutputValue, 1),
        "output value",
    );
}

#[test]
#[ignore = "needs the native contract message as a signing input"]
fn indexed_output_nonce_change_is_rejected() {
    assert_rejected_in_execution(
        evaluate(CONTRACT, Tx::default(), Change::OutputNonce, 1),
        "output nonce",
    );
}

#[test]
#[ignore = "needs the native contract message as a signing input"]
fn input_utxo_value_change_is_rejected() {
    assert_rejected_in_execution(
        evaluate(CONTRACT, Tx::default(), Change::UtxoValue, 1),
        "utxo value",
    );
}

#[test]
#[ignore = "needs the native contract message as a signing input"]
fn raw_locktime_change_is_rejected() {
    assert_rejected_in_execution(
        evaluate(CONTRACT, Tx::default(), Change::LockTime, 1),
        "locktime",
    );
}

#[test]
#[ignore = "needs the native contract message as a signing input"]
fn version_change_is_rejected() {
    assert_rejected_in_execution(evaluate(CONTRACT, Tx::default(), Change::Version, 1), "version");
}

#[test]
#[ignore = "needs the native contract message as a signing input"]
fn input_sequence_change_is_rejected() {
    assert_rejected_in_execution(
        evaluate(CONTRACT, Tx::default(), Change::Sequence, 1),
        "sequence",
    );
}

#[test]
#[ignore = "needs the native contract message as a signing input"]
fn current_index_change_is_rejected() {
    let tx = Tx {
        outputs: 2,
        other_input: true,
        ..Tx::default()
    };
    assert_rejected_in_execution(evaluate(CONTRACT, tx, Change::Index, 1), "index");
}

#[test]
#[ignore = "needs the native contract message as a signing input"]
fn executing_leaf_change_is_rejected() {
    assert_rejected_in_execution(evaluate(CONTRACT, Tx::default(), Change::Leaf, 1), "leaf");
}

#[test]
#[ignore = "needs the native contract message as a signing input"]
fn missing_indexed_output_with_valid_signature_is_rejected() {
    let tx = Tx {
        outputs: 0,
        ..Tx::default()
    };
    assert_rejected_in_execution(evaluate(CONTRACT, tx, Change::None, 1), "missing output");
}
