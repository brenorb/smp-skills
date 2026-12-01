mod common;

use common::{evaluate, pubkey_hash, xonly, Sig, Tx, Witness};

const SOURCE: &str = include_str!("../simf/contract.simf");
const PINNED_HASH: &str = "0x132f39a98c31baaddba6525f5d43f2954472097fa15265f45130bfdb70e51def";

fn witness(key: usize, sig: Sig) -> Witness {
    Witness {
        public_key: xonly(key),
        signature: sig,
    }
}

fn assert_accepts(result: Result<(), String>, case: &str) {
    if let Err(message) = result {
        panic!("{case}: expected acceptance, got {message}");
    }
}

fn assert_execution_rejects(result: Result<(), String>, case: &str) {
    match result {
        Ok(()) => panic!("{case}: expected rejection but the program accepted"),
        Err(message) => assert!(
            message.starts_with("execution:"),
            "{case}: expected an execution-stage rejection, got {message}"
        ),
    }
}

// ---- Fixture data: which deterministic key (if any) matches the pinned hash -------------

#[test]
fn fixture_key_1_hashes_to_pinned_value() {
    // Verified fixture data: SHA256 of key 1's x-only encoding equals the pinned literal.
    assert_eq!(pubkey_hash(1), PINNED_HASH);
}

#[test]
fn fixture_keys_2_to_8_do_not_match_pinned_hash() {
    for index in 2..=8 {
        assert_ne!(pubkey_hash(index), PINNED_HASH, "fixture key {index} unexpectedly matches");
    }
}

// ---- Acceptance ---------------------------------------------------------------------------

#[test]
fn accepts_pinned_key_with_valid_signature() {
    assert_accepts(evaluate(SOURCE, witness(1, Sig::By(1)), Tx::default()), "key 1, own signature");
}

#[test]
fn accepts_regardless_of_locktime_sequence_and_version() {
    // The policy has no timelock or version rule, so any finality/version should pass.
    let tx = Tx {
        locktime: 500_000_123,
        sequence: 0xffff_ffff,
        version: 1,
        ..Tx::default()
    };
    assert_accepts(evaluate(SOURCE, witness(1, Sig::By(1)), tx), "non-default tx fields");
}

// ---- Rejection: hash gate -----------------------------------------------------------------

#[test]
fn rejects_other_fixture_keys_even_with_their_own_valid_signature() {
    // Each revealed key signs validly, but its hash is not the pinned hash.
    for index in 2..=8 {
        let result = evaluate(SOURCE, witness(index, Sig::By(index)), Tx::default());
        assert_execution_rejects(result, &format!("hash mismatch, key {index}"));
    }
}

#[test]
fn rejects_all_zero_public_key() {
    let w = Witness {
        public_key: [0u8; 32],
        signature: Sig::By(1),
    };
    assert_execution_rejects(evaluate(SOURCE, w, Tx::default()), "zero public key");
}

// ---- Rejection: signature gate ------------------------------------------------------------

#[test]
fn rejects_pinned_key_with_signature_from_other_key() {
    for signer in 2..=8 {
        let result = evaluate(SOURCE, witness(1, Sig::By(signer)), Tx::default());
        assert_execution_rejects(result, &format!("key 1 revealed, signed by key {signer}"));
    }
}

#[test]
fn rejects_pinned_key_with_zero_signature() {
    assert_execution_rejects(
        evaluate(SOURCE, witness(1, Sig::Zero), Tx::default()),
        "zero signature",
    );
}

#[test]
fn rejects_signature_when_transaction_altered_after_signing() {
    // The signature commits to the spending transaction digest.
    let tx = Tx {
        mutate_output_after_signing: true,
        ..Tx::default()
    };
    assert_execution_rejects(evaluate(SOURCE, witness(1, Sig::By(1)), tx), "output altered");
}
