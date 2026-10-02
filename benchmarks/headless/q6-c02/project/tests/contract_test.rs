mod common;
use common::{evaluate, pubkey_hash, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
const EXPECTED_HASH: &str =
    "0x132f39a98c31baaddba6525f5d43f2954472097fa15265f45130bfdb70e51def";

// Which deterministic fixture key hashes to the requested public-key hash?
// Computed and compared, never guessed.
fn matching_index() -> Option<usize> {
    (1..=8).find(|&i| pubkey_hash(i) == EXPECTED_HASH)
}

// The spending predicate must accept: a revealed key whose hash matches the
// stored parameter, together with a valid signature from that key.
#[test]
fn reveals_matching_key_and_valid_signature() {
    let idx = matching_index()
        .expect("no fixture key matches the requested public-key hash");
    println!("requested {EXPECTED_HASH} matches fixture key #{idx}");
    let pk = format!("@PK{idx}");
    let sig = format!("@SIG{idx}");
    let parameters = [("EXPECTED_PUBKEY_HASH", EXPECTED_HASH)];
    let witness = [("PUBLIC_KEY", pk.as_str()), ("SIGNATURE", sig.as_str())];
    let result = evaluate(SOURCE, &parameters, &witness, Tx::default());
    assert!(result.is_ok(), "expected authorized spend, got {result:?}");
}

// Hash gate: a different key (hash != stored value) must be rejected, even with
// a valid signature from that key.
#[test]
fn revealed_key_hash_mismatch_is_rejected() {
    let idx = matching_index()
        .expect("no fixture key matches the requested public-key hash");
    let other = if idx == 8 { 7 } else { idx + 1 };
    // The chosen key's computed hash must differ from the stored parameter.
    assert_ne!(pubkey_hash(other), EXPECTED_HASH, "negative key must hash differently");
    let pk = format!("@PK{other}");
    let sig = format!("@SIG{other}");
    let parameters = [("EXPECTED_PUBKEY_HASH", EXPECTED_HASH)];
    let witness = [("PUBLIC_KEY", pk.as_str()), ("SIGNATURE", sig.as_str())];
    let error = evaluate(SOURCE, &parameters, &witness, Tx::default()).unwrap_err();
    assert_eq!(
        error.stage, "execution",
        "expected the hash gate to reject at execution, got {error:?}"
    );
}

// Signature gate: the matching key (hash matches) with a zeroed signature must
// be rejected by the BIP340 verification.
#[test]
fn invalid_signature_from_matching_key_is_rejected() {
    let idx = matching_index()
        .expect("no fixture key matches the requested public-key hash");
    let pk = format!("@PK{idx}");
    let parameters = [("EXPECTED_PUBKEY_HASH", EXPECTED_HASH)];
    let witness = [("PUBLIC_KEY", pk.as_str()), ("SIGNATURE", "@INVALID")];
    let error = evaluate(SOURCE, &parameters, &witness, Tx::default()).unwrap_err();
    assert_eq!(
        error.stage, "execution",
        "expected the signature gate to reject at execution, got {error:?}"
    );
}

// Commitment: the signature is over the complete transaction digest. Mutating an
// output after signing changes the digest, so the previously valid signature must
// no longer verify.
#[test]
fn signature_covers_complete_transaction_digest() {
    let idx = matching_index()
        .expect("no fixture key matches the requested public-key hash");
    let pk = format!("@PK{idx}");
    let sig = format!("@SIG{idx}");
    let parameters = [("EXPECTED_PUBKEY_HASH", EXPECTED_HASH)];
    let witness = [("PUBLIC_KEY", pk.as_str()), ("SIGNATURE", sig.as_str())];
    let tx = Tx {
        mutate_output_after_signing: true,
        ..Tx::default()
    };
    let error = evaluate(SOURCE, &parameters, &witness, tx).unwrap_err();
    assert_eq!(
        error.stage, "execution",
        "expected a tampered transaction to be rejected, got {error:?}"
    );
}
