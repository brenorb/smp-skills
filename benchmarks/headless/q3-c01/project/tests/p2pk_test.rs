mod common;

use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/p2pk.simf");

/// Positive: the bound key's valid signature over the complete transaction
/// digest authorizes the spend.
#[test]
fn bound_key_signature_authorizes_spend() {
    let parameters = [("PUBLIC_KEY", "@PK1")];
    let witness = [("SIGNATURE", "@SIG1")];
    assert!(evaluate(SOURCE, &parameters, &witness, Tx::default()).is_ok());
}

/// Negative: a malformed signature (64 zero bytes) must reject.
#[test]
fn invalid_signature_rejects() {
    let parameters = [("PUBLIC_KEY", "@PK1")];
    let witness = [("SIGNATURE", "@INVALID")];
    let error = evaluate(SOURCE, &parameters, &witness, Tx::default()).unwrap_err();
    assert_eq!(
        error.stage, "execution",
        "malformed signature should fail execution, got: {error:?}"
    );
}

/// Negative: a signature validly produced by a different key must reject,
/// even though it is a well-formed signature over the same complete
/// transaction digest. This is the "exactly one public key" gate.
#[test]
fn wrong_key_signature_rejects() {
    let parameters = [("PUBLIC_KEY", "@PK2")];
    let witness = [("SIGNATURE", "@SIG1")];
    let error = evaluate(SOURCE, &parameters, &witness, Tx::default()).unwrap_err();
    assert_eq!(
        error.stage, "execution",
        "signature from the wrong key should fail execution, got: {error:?}"
    );
}

/// Negative: the signature commits to the complete transaction. Mutating an
/// output after signing changes the digest, so the previously valid signature
/// must no longer verify.
#[test]
fn altered_transaction_rejects() {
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
        "altered transaction should fail execution, got: {error:?}"
    );
}
