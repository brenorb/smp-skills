mod common;
use common::{Input, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Deployment key A (x-only), as a literal.
const KEY_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
/// Deployment key B, used only to show the parameter is really bound.
const KEY_B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

/// The instantiated benchmark contract: parameter PUBLIC_KEY = A, witness SIGNATURE.
fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
        .param("PUBLIC_KEY", KEY_A)
        .witness("SIGNATURE", "@SIG1")
}

#[test]
fn fixture_secret_1_is_key_a() {
    // @PK1 / @SIG1 are the test secret 1; it must be the fixed key A literal.
    assert_eq!(common::pubkey(1).to_string(), KEY_A);
}

#[test]
fn key_a_signature_accepts() {
    spend().accepts();
}

#[test]
fn key_a_signature_accepts_with_param_as_test_key() {
    // Same authorization with the parameter supplied as the test key 1 reference.
    Spend::new(SOURCE)
        .param("PUBLIC_KEY", "@PK1")
        .witness("SIGNATURE", "@SIG1")
        .accepts();
}

#[test]
fn other_key_signature_rejects() {
    spend().witness("SIGNATURE", "@SIG2").rejects();
}

#[test]
fn invalid_signature_rejects() {
    spend().witness("SIGNATURE", "@INVALID").rejects();
}

#[test]
fn signature_over_other_message_rejects() {
    // A valid Schnorr signature by key A, but over a digest that is not sig_all_hash.
    spend()
        .witness("SIGNATURE", "@MSG1")
        .message(|_| common::sha256(b"not the sig_all_hash digest"))
        .rejects();
}

#[test]
fn parameter_is_bound_to_key_b() {
    // Same signer (key A's secret) against a contract instantiated with key B must reject.
    Spend::new(SOURCE)
        .param("PUBLIC_KEY", KEY_B)
        .witness("SIGNATURE", "@SIG1")
        .rejects();
    // Key B's own signature is accepted by the B instance.
    Spend::new(SOURCE)
        .param("PUBLIC_KEY", KEY_B)
        .witness("SIGNATURE", "@SIG2")
        .accepts();
}

#[test]
fn signature_covers_locktime_and_version() {
    let base = Tx::default();
    spend().signed_tx(base.clone()).tx(Tx { locktime: 5, ..Tx::default() }).rejects();
    spend().signed_tx(base.clone()).tx(Tx { version: 1, ..Tx::default() }).rejects();
    spend().tx(Tx { locktime: 5, ..Tx::default() }).accepts();
}

#[test]
fn signature_covers_outputs() {
    let changed = Tx {
        outputs: vec![common::Output { amount: 1, ..Default::default() }, common::Output::fee(98_999)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(changed.clone()).rejects();
    spend().tx(changed).accepts();
}

#[test]
fn signature_covers_every_input() {
    let more = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(more.clone()).rejects();
    spend().tx(more).accepts();
}

#[test]
fn signature_covers_executing_index() {
    let two = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    let other_index = Tx { index: 1, ..two.clone() };
    spend().signed_tx(two.clone()).tx(other_index).rejects();
    spend().tx(two).accepts();
}
