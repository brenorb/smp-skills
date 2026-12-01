mod common;
use common::{Input, Output, Spend, Tx, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

const PREIMAGE: [u8; 32] = [0x11; 32];

fn hex32(bytes: &[u8; 32]) -> String {
    format!("0x{}", hex::encode(bytes))
}

/// Challenge literal: SHA-256 of the 32 raw bytes, computed by the independent fixture hash.
fn challenge_of(preimage: &[u8; 32]) -> String {
    hex32(&sha256(preimage))
}

/// A spend of the challenge program whose witness is `preimage`.
fn spend(challenge: &str, preimage: &str) -> Spend<'static> {
    Spend::new(SOURCE).param("CHALLENGE", challenge).witness("PREIMAGE", preimage)
}

#[test]
fn correct_preimage_accepts() {
    spend(&challenge_of(&PREIMAGE), &hex32(&PREIMAGE)).accepts();
}

#[test]
fn known_answer_zero_preimage_accepts() {
    // SHA-256 of 32 zero bytes, a published test vector; checks the contract's hash
    // against a fixed literal rather than the fixture's own computation.
    let challenge = "0x66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925";
    spend(challenge, &hex32(&[0; 32])).accepts();
}

#[test]
fn wrong_preimage_rejects() {
    spend(&challenge_of(&PREIMAGE), &hex32(&[0x12; 32])).rejects();
    spend(&challenge_of(&PREIMAGE), &hex32(&[0; 32])).rejects();
}

#[test]
fn single_bit_flip_rejects() {
    let mut flipped = PREIMAGE;
    flipped[31] ^= 1;
    spend(&challenge_of(&PREIMAGE), &hex32(&flipped)).rejects();
}

#[test]
fn witness_is_hashed_once() {
    // The witness equal to the challenge is H(H(P)) != H(P): it must reject.
    let challenge = challenge_of(&PREIMAGE);
    let digest: [u8; 32] = sha256(&PREIMAGE);
    spend(&challenge, &hex32(&digest)).rejects();
}

#[test]
fn preimage_must_be_32_bytes() {
    let short = format!("0x{}", "11".repeat(31));
    let long = format!("0x{}", "11".repeat(33));
    for bad in [short, long] {
        let result = spend(&challenge_of(&PREIMAGE), &bad).run();
        let failure = result.expect_err("a non-32-byte witness must not run");
        assert_eq!(failure.stage, "witness", "unexpected failure: {failure:?}");
    }
}

#[test]
fn missing_witness_fails_at_satisfaction() {
    let failure = Spend::new(SOURCE)
        .param("CHALLENGE", &challenge_of(&PREIMAGE))
        .run()
        .expect_err("no witness supplied");
    assert_eq!(failure.stage, "satisfaction", "unexpected failure: {failure:?}");
}

#[test]
fn missing_challenge_fails_at_arguments() {
    let failure = Spend::new(SOURCE)
        .witness("PREIMAGE", &hex32(&PREIMAGE))
        .run()
        .expect_err("no challenge supplied");
    assert_eq!(failure.stage, "arguments", "unexpected failure: {failure:?}");
}

#[test]
fn acceptance_ignores_transaction_fields() {
    let challenge = challenge_of(&PREIMAGE);
    let preimage = hex32(&PREIMAGE);
    // Lock time, final and non-final sequences, transaction version.
    spend(&challenge, &preimage).tx(Tx::locktime(0)).accepts();
    spend(&challenge, &preimage).tx(Tx::locktime(500_000)).accepts();
    spend(&challenge, &preimage).tx(Tx::locktime(1_700_000_000)).accepts();
    spend(&challenge, &preimage).tx(Tx::sequence(0xffff_ffff)).accepts();
    spend(&challenge, &preimage).tx(Tx { version: 1, ..Default::default() }).accepts();
    // Different outputs, amounts and scripts.
    let outputs = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    spend(&challenge, &preimage).tx(outputs).accepts();
    // Extra input executed at index 1 and an unrelated input at index 0.
    let two_inputs = Tx {
        inputs: vec![
            Input { txid: [9; 32], amount: 5, ..Default::default() },
            Input::default(),
        ],
        index: 1,
        ..Default::default()
    };
    spend(&challenge, &preimage).tx(two_inputs).accepts();
}
