mod common;
use common::{Input, Output, Spend, Tx, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// The secret preimage used for the positive cases (independent of the contract's code).
const PREIMAGE: [u8; 32] = [
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f,
    0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b, 0x1c, 0x1d, 0x1e, 0x1f,
];

fn lit(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(bytes))
}

/// Deployment hash: SHA-256 of the raw 32 bytes of `preimage`, computed with the host crate.
fn target_for(preimage: &[u8]) -> String {
    lit(&sha256(preimage))
}

fn challenge(target: &str, witness: &str) -> Spend<'static> {
    Spend::new(SOURCE).param("TARGET_HASH", target).witness("PREIMAGE", witness)
}

fn good() -> Spend<'static> {
    challenge(&target_for(&PREIMAGE), &lit(&PREIMAGE))
}

// ---- acceptance ----

#[test]
fn accepts_preimage_of_target() {
    good().accepts();
}

#[test]
fn accepts_independent_of_transaction_fields() {
    // No signature or transaction constraint is imposed: any transaction shape passes.
    good().tx(Tx::locktime(500)).accepts();
    good().tx(Tx::sequence(0)).accepts();
    good().tx(Tx { version: 1, ..Default::default() }).accepts();
    good().tx(Tx { version: 3, locktime: 500_000_123, ..Default::default() }).accepts();
    good().tx(Tx { outputs: vec![Output::fee(100_000)], ..Default::default() }).accepts();
    good().tx(Tx { outputs: vec![], ..Default::default() }).accepts();
    good()
        .tx(Tx {
            inputs: vec![Input::default(), Input { txid: [9; 32], vout: 3, ..Default::default() }],
            index: 1,
            ..Default::default()
        })
        .accepts();
}

#[test]
fn accepts_with_any_deployment_target_matching_its_preimage() {
    let other = [0xabu8; 32];
    challenge(&target_for(&other), &lit(&other)).accepts();
}

// ---- rejection ----

#[test]
fn rejects_wrong_preimage() {
    let mut wrong = PREIMAGE;
    wrong[0] ^= 1;
    challenge(&target_for(&PREIMAGE), &lit(&wrong)).rejects();
}

#[test]
fn rejects_all_zero_witness() {
    challenge(&target_for(&PREIMAGE), &lit(&[0u8; 32])).rejects();
}

#[test]
fn rejects_target_itself_as_preimage() {
    // The witness must be the preimage, not the hash of the preimage (no double hashing).
    let target = target_for(&PREIMAGE);
    challenge(&target, &target).rejects();
}

#[test]
fn rejects_preimage_of_a_different_target() {
    let other = [0xabu8; 32];
    challenge(&target_for(&other), &lit(&PREIMAGE)).rejects();
}

#[test]
fn rejects_witness_that_is_not_32_bytes() {
    let short = lit(&PREIMAGE[..31]);
    let long = format!("{}00", lit(&PREIMAGE));
    for w in [short, long] {
        let err = challenge(&target_for(&PREIMAGE), &w)
            .run()
            .expect_err("a non-32-byte witness must not be accepted");
        assert_eq!(err.stage, "witness", "unexpected stage for {w}: {}", err.message);
    }
}

#[test]
fn rejects_missing_witness() {
    let err = Spend::new(SOURCE)
        .param("TARGET_HASH", &target_for(&PREIMAGE))
        .run()
        .expect_err("a spend without the witness must fail");
    assert_eq!(err.stage, "satisfaction", "unexpected failure: {}", err.message);
}

#[test]
fn rejects_wrong_preimage_under_every_transaction_shape() {
    let mut wrong = PREIMAGE;
    wrong[31] ^= 0x80;
    challenge(&target_for(&PREIMAGE), &lit(&wrong)).tx(Tx::locktime(7)).rejects();
    challenge(&target_for(&PREIMAGE), &lit(&wrong)).tx(Tx::sequence(0)).rejects();
}
