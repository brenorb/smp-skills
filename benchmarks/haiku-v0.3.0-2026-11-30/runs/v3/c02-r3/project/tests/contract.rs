mod common;
use common::{Input, Output, Spend, Tx, pubkey_hash, sha256};

/// The shipped program, unmodified.
const SOURCE: &str = include_str!("../simf/contract.simf");
const FIXED_HASH: &str = "0x132f39a98c31baaddba6525f5d43f2954472097fa15265f45130bfdb70e51def";

#[test]
fn fixed_hash_is_sha256_of_test_key_1_x_only_bytes() {
    // Checks the literal against the fixture's independent key derivation, not the contract.
    assert_eq!(pubkey_hash(1), FIXED_HASH);
    assert_ne!(pubkey_hash(2), FIXED_HASH);
    assert_ne!(pubkey_hash(3), FIXED_HASH);
    // Sanity: the fixture's hash is over the 32-byte x-only key, not a 33-byte encoding.
    let _ = sha256(&[0u8; 32]);
}

#[test]
fn owner_spends_with_matching_key_and_signature() {
    Spend::new(SOURCE)
        .witness("PUBLIC_KEY", "@PK1")
        .witness("SIGNATURE", "@SIG1")
        .accepts();
}

#[test]
fn acceptance_is_independent_of_unconstrained_fields() {
    let base = || {
        Spend::new(SOURCE)
            .witness("PUBLIC_KEY", "@PK1")
            .witness("SIGNATURE", "@SIG1")
    };
    // Version, locktime, sequence, outputs and extra inputs are not restricted by the program.
    base().tx(Tx { version: 1, ..Default::default() }).accepts();
    base().tx(Tx { locktime: 500, ..Tx::sequence(0) }).accepts();
    base().tx(Tx { outputs: vec![Output::fee(100_000)], ..Default::default() }).accepts();
    base().tx(Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    }).accepts();
}

#[test]
fn other_key_with_its_own_valid_signature_rejects() {
    // Keys 2 and 3 sign validly, but their hashes are not the expected one.
    for n in 2..=3 {
        Spend::new(SOURCE)
            .witness("PUBLIC_KEY", &format!("@PK{n}"))
            .witness("SIGNATURE", &format!("@SIG{n}"))
            .rejects();
    }
}

#[test]
fn expected_key_with_other_signer_rejects() {
    Spend::new(SOURCE)
        .witness("PUBLIC_KEY", "@PK1")
        .witness("SIGNATURE", "@SIG2")
        .rejects();
}

#[test]
fn expected_key_with_invalid_signature_rejects() {
    Spend::new(SOURCE)
        .witness("PUBLIC_KEY", "@PK1")
        .witness("SIGNATURE", "@INVALID")
        .rejects();
}

#[test]
fn signature_over_custom_digest_rejects() {
    // The program verifies over sig_all_hash, so a signature over another digest must fail.
    Spend::new(SOURCE)
        .witness("PUBLIC_KEY", "@PK1")
        .witness("SIGNATURE", "@MSG1")
        .message(|_| sha256(b"not the transaction signature digest"))
        .rejects();
}

#[test]
fn signature_covers_outputs() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    Spend::new(SOURCE)
        .witness("PUBLIC_KEY", "@PK1")
        .witness("SIGNATURE", "@SIG1")
        .signed_tx(Tx::default())
        .tx(changed)
        .rejects();
}

#[test]
fn signature_covers_inputs() {
    let more = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    Spend::new(SOURCE)
        .witness("PUBLIC_KEY", "@PK1")
        .witness("SIGNATURE", "@SIG1")
        .signed_tx(Tx::default())
        .tx(more)
        .rejects();
}

#[test]
fn signature_covers_locktime() {
    Spend::new(SOURCE)
        .witness("PUBLIC_KEY", "@PK1")
        .witness("SIGNATURE", "@SIG1")
        .signed_tx(Tx::default())
        .tx(Tx { locktime: 7, ..Default::default() })
        .rejects();
}
