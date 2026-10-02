//! C01: funds locked to exactly one public key.
//!
//! The spend predicate accepts a BIP340 signature only if it was made by the
//! single locked key over the *complete* transaction digest (`sig_all_hash`).
//! Everything below exercises the real predicate end to end through the
//! offline execution fixture (a genuine Elements transaction, real Schnorr
//! signatures over its `sighash_all`, and `BitMachine` execution).

mod common;
use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/p2pk.simf");

/// Acceptance: the one authorized key signs the complete digest -> spend valid.
#[test]
fn valid_signature_from_locked_key_is_accepted() {
    let parameters = [("PUBLIC_KEY", "@PK1")];
    let witness = [("SIGNATURE", "@SIG1")];
    assert!(
        evaluate(SOURCE, &parameters, &witness, Tx::default()).is_ok(),
        "a valid signature from the locked key over the complete digest must be accepted"
    );
}

/// Rejection: a signature that is *valid for a different key* must be rejected,
/// because the contract is locked to exactly one public key.
#[test]
fn valid_signature_from_wrong_key_is_rejected() {
    // Contract locked to key 2, but the signature was produced by key 1.
    let parameters = [("PUBLIC_KEY", "@PK2")];
    let witness = [("SIGNATURE", "@SIG1")];
    let error = evaluate(SOURCE, &parameters, &witness, Tx::default()).unwrap_err();
    assert_eq!(
        error.stage, "execution",
        "a foreign key's valid signature must fail in execution, not earlier: {error:?}"
    );
}

/// Rejection: a malformed (all-zero) signature must be rejected.
#[test]
fn invalid_signature_is_rejected() {
    let parameters = [("PUBLIC_KEY", "@PK1")];
    let witness = [("SIGNATURE", "@INVALID")];
    let error = evaluate(SOURCE, &parameters, &witness, Tx::default()).unwrap_err();
    assert_eq!(
        error.stage, "execution",
        "an invalid signature must fail in execution: {error:?}"
    );
}

/// Rejection: the signature commits to the *complete* transaction digest.
/// If the output is mutated after signing, the digest no longer matches and
/// the previously valid signature must no longer authorize the spend.
#[test]
fn mutated_transaction_is_rejected() {
    let parameters = [("PUBLIC_KEY", "@PK1")];
    let witness = [("SIGNATURE", "@SIG1")];
    let error = evaluate(
        SOURCE,
        &parameters,
        &witness,
        Tx {
            mutate_output_after_signing: true,
            ..Tx::default()
        },
    )
    .unwrap_err();
    assert_eq!(
        error.stage, "execution",
        "a signature over the pre-mutation digest must not authorize the altered tx: {error:?}"
    );
}
