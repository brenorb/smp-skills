mod common;
use common::{Input, Output, Spend, Tx, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Sample deployment key A (x-only). This equals the x-only key of test secret 1 (the generator).
const A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
/// Sample key B, used only as a different deployment key.
const B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

/// The contract instantiated with key A; the witness is supplied by each test.
fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).param("PUBLIC_KEY", A)
}

#[test]
fn sample_key_a_is_test_key_one() {
    assert_eq!(A, common::pubkey(1));
}

// ---------- acceptance ----------

#[test]
fn key_a_signature_accepts() {
    spend().witness("SIGNATURE", "@SIG1").accepts();
}

#[test]
fn key_a_signature_accepts_across_locktime_and_sequence() {
    // Neither lock_time nor sequence is restricted by the request.
    spend().witness("SIGNATURE", "@SIG1").tx(Tx::locktime(5)).accepts();
    spend().witness("SIGNATURE", "@SIG1").tx(Tx::locktime(600_000_000)).accepts();
    spend().witness("SIGNATURE", "@SIG1").tx(Tx::sequence(0xffff_ffff)).accepts();
    spend().witness("SIGNATURE", "@SIG1").tx(Tx::sequence(0)).accepts();
}

#[test]
fn key_a_signature_accepts_with_other_outputs_version_and_inputs() {
    // Output count/shape, version and extra inputs are not restricted by the request.
    let many_outputs = Tx {
        outputs: vec![Output::default(), Output { amount: 500, ..Default::default() }, Output::fee(500)],
        ..Default::default()
    };
    spend().witness("SIGNATURE", "@SIG1").tx(many_outputs).accepts();

    let v1 = Tx { version: 1, ..Default::default() };
    spend().witness("SIGNATURE", "@SIG1").tx(v1).accepts();

    let three_inputs = Tx {
        inputs: vec![
            Input::default(),
            Input { txid: [9; 32], amount: 7, ..Default::default() },
            Input { txid: [8; 32], script: vec![0x52], ..Default::default() },
        ],
        index: 1,
        ..Default::default()
    };
    spend().witness("SIGNATURE", "@SIG1").tx(three_inputs).accepts();
}

#[test]
fn key_a_signature_accepts_custom_digest_equal_to_sig_all_hash() {
    // Digest computed through the environment's native jet, passed explicitly as the message.
    spend()
        .witness("SIGNATURE", "@MSG1")
        .message(|env| <[u8; 32]>::try_from(env.jet("sig_all_hash")).unwrap())
        .accepts();
}

#[test]
fn key_b_signature_accepts_when_b_is_the_deployment_key() {
    // Same program, different deployment key: the parameter is what gets checked.
    Spend::new(SOURCE).param("PUBLIC_KEY", B).witness("SIGNATURE", "@SIG2").accepts();
}

// ---------- rejection ----------

#[test]
fn other_key_signature_rejects() {
    spend().witness("SIGNATURE", "@SIG2").rejects();
    spend().witness("SIGNATURE", "@SIG3").rejects();
}

#[test]
fn key_a_param_rejects_key_b_signature() {
    spend().witness("SIGNATURE", "@SIG2").rejects();
    Spend::new(SOURCE).param("PUBLIC_KEY", B).witness("SIGNATURE", "@SIG1").rejects();
}

#[test]
fn invalid_signature_rejects() {
    spend().witness("SIGNATURE", "@INVALID").rejects();
}

#[test]
fn signature_over_a_different_message_rejects() {
    spend().witness("SIGNATURE", "@MSG1").message(|_| sha256(b"not the transaction digest")).rejects();
}

#[test]
fn signature_covers_outputs() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    spend().witness("SIGNATURE", "@SIG1").signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn signature_covers_inputs() {
    let more = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    spend().witness("SIGNATURE", "@SIG1").signed_tx(Tx::default()).tx(more).rejects();
}

#[test]
fn signature_covers_version_and_locktime() {
    spend().witness("SIGNATURE", "@SIG1").signed_tx(Tx::default()).tx(Tx { version: 1, ..Default::default() }).rejects();
    spend().witness("SIGNATURE", "@SIG1").signed_tx(Tx::default()).tx(Tx::locktime(7)).rejects();
}

#[test]
fn missing_witness_fails_at_satisfaction() {
    match spend().run() {
        Err(failure) => assert_eq!(failure.stage, "satisfaction", "unexpected failure: {failure:?}"),
        Ok(()) => panic!("missing witness must not succeed"),
    }
}
