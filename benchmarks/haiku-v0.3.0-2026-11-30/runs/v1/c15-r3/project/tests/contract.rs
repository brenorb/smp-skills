mod common;
use common::{evaluate, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Fixed key A (0x79be...) is the x-only generator point, i.e. fixture key 1 (secret 1).
// Fixture @SIGn values are BIP340 signatures over the fixture's native sig_all digest,
// NOT over this contract's digest, so every spend below must be rejected at execution
// unless the contract's digest were equal to sig_all_hash for that transaction.

#[test]
fn fixture_key_one_is_fixed_key_a() {
    // Compile/instantiate sanity: a program with no arguments compiles and reaches
    // execution with a well-formed witness, so rejections below are not compile errors.
    let key_a = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let src = format!(
        "fn main() {{ let k: Pubkey = {key_a}; jet::bip_0340_verify((k, jet::sig_all_hash()), witness::SIG) }}"
    );
    let r = evaluate(&src, &[], &[("SIG", "@SIG1")], Tx::default());
    assert!(r.is_ok(), "fixture key 1 should sign sig_all for key A: {r:?}");
}

#[test]
fn zero_signature_is_rejected() {
    let err = evaluate(SOURCE, &[], &[("SIGNATURE", "@INVALID")], Tx::default()).unwrap_err();
    assert_eq!(err.stage, "execution", "{err:?}");
}

#[test]
fn key_a_signature_over_sig_all_hash_is_rejected() {
    // Valid BIP340 signature by key A, but over sig_all_hash rather than the contract digest.
    let err = evaluate(SOURCE, &[], &[("SIGNATURE", "@SIG1")], Tx::default()).unwrap_err();
    assert_eq!(err.stage, "execution", "{err:?}");
}

#[test]
fn other_key_signature_is_rejected() {
    for index in 2..=8 {
        let sig = format!("@SIG{index}");
        let err = evaluate(SOURCE, &[], &[("SIGNATURE", sig.as_str())], Tx::default()).unwrap_err();
        assert_eq!(err.stage, "execution", "index {index}: {err:?}");
    }
}

#[test]
fn key_a_signature_rejected_after_locktime_and_version_changes() {
    for tx in [
        Tx { locktime: 1, ..Tx::default() },
        Tx { locktime: 500_000_000, ..Tx::default() },
        Tx { version: 3, ..Tx::default() },
        Tx { sequence: 0xffff_ffff, ..Tx::default() },
        Tx { other_sequence: Some(7), ..Tx::default() },
    ] {
        let err = evaluate(SOURCE, &[], &[("SIGNATURE", "@SIG1")], tx).unwrap_err();
        assert_eq!(err.stage, "execution", "{tx:?}: {err:?}");
    }
}

#[test]
fn altered_output_after_signing_is_rejected() {
    let tx = Tx { mutate_output_after_signing: true, ..Tx::default() };
    let err = evaluate(SOURCE, &[], &[("SIGNATURE", "@SIG1")], tx).unwrap_err();
    assert_eq!(err.stage, "execution", "{err:?}");
}

#[test]
fn missing_signature_witness_is_rejected_at_satisfaction() {
    let err = evaluate(SOURCE, &[], &[], Tx::default()).unwrap_err();
    assert_eq!(err.stage, "satisfaction", "{err:?}");
}

#[test]
fn malformed_signature_witness_is_rejected_at_parsing() {
    let err = evaluate(SOURCE, &[], &[("SIGNATURE", "0x1234")], Tx::default()).unwrap_err();
    assert_eq!(err.stage, "witness-parsing", "{err:?}");
}
