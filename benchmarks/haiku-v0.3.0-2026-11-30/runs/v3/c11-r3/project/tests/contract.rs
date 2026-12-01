mod common;
use common::{Input, Output, Spend, Tx, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

fn hex_literal(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(bytes))
}

/// Spend whose deployment target is SHA-256 of `preimage`, revealing `preimage`.
fn spend(preimage: &[u8; 32]) -> Spend<'static> {
    Spend::new(SOURCE)
        .param("TARGET_HASH", &hex_literal(&sha256(preimage)))
        .witness("PREIMAGE", &hex_literal(preimage))
}

fn sample_preimages() -> Vec<[u8; 32]> {
    let mut counting = [0u8; 32];
    for (i, b) in counting.iter_mut().enumerate() {
        *b = i as u8;
    }
    vec![[0u8; 32], [1u8; 32], [0xff; 32], counting]
}

#[test]
fn accepts_preimage_of_target() {
    for preimage in sample_preimages() {
        spend(&preimage).accepts();
    }
}

#[test]
fn accepts_regardless_of_transaction_shape() {
    let preimage = [0x42u8; 32];
    // Version, locktime, sequence and extra outputs are not constrained.
    spend(&preimage).tx(Tx { version: 1, locktime: 1_000, ..Tx::sequence(0) }).accepts();
    spend(&preimage).tx(Tx { version: 0, ..Tx::default() }).accepts();
    spend(&preimage).tx(Tx::locktime(500_000_123)).accepts();
    // Another input is the executing one, and no output or fee policy is imposed.
    let multi = Tx {
        inputs: vec![
            Input::default(),
            Input { txid: [9; 32], sequence: 0, amount: 7, ..Default::default() },
        ],
        outputs: vec![Output::fee(5_000)],
        index: 1,
        ..Default::default()
    };
    spend(&preimage).tx(multi).accepts();
}

#[test]
fn rejects_preimage_of_other_target() {
    let target_of = [0x11u8; 32];
    let mut wrong = target_of;
    wrong[31] ^= 1;
    // Witness differs from the preimage of the deployed target by one bit.
    Spend::new(SOURCE)
        .param("TARGET_HASH", &hex_literal(&sha256(&target_of)))
        .witness("PREIMAGE", &hex_literal(&wrong))
        .rejects();
}

#[test]
fn rejects_zero_and_all_ones_against_random_target() {
    let target = sha256(b"some other challenge");
    for witness in [[0u8; 32], [0xffu8; 32]] {
        Spend::new(SOURCE)
            .param("TARGET_HASH", &hex_literal(&target))
            .witness("PREIMAGE", &hex_literal(&witness))
            .rejects();
    }
}

#[test]
fn rejects_hash_of_hex_text_instead_of_raw_bytes() {
    // The contract must hash the 32 raw bytes, not their hexadecimal text.
    let preimage = [0xabu8; 32];
    let text_hash = sha256(hex::encode(preimage).as_bytes());
    Spend::new(SOURCE)
        .param("TARGET_HASH", &hex_literal(&text_hash))
        .witness("PREIMAGE", &hex_literal(&preimage))
        .rejects();
}

#[test]
fn rejects_byte_reversed_target() {
    let preimage = [0x5au8; 32];
    let mut reversed = sha256(&preimage);
    reversed.reverse();
    Spend::new(SOURCE)
        .param("TARGET_HASH", &hex_literal(&reversed))
        .witness("PREIMAGE", &hex_literal(&preimage))
        .rejects();
}

#[test]
fn rejects_double_hash_of_preimage() {
    // SHA-256 of the preimage is the target; a witness equal to that target is a second preimage.
    let preimage = [0x33u8; 32];
    let target = sha256(&preimage);
    Spend::new(SOURCE)
        .param("TARGET_HASH", &hex_literal(&target))
        .witness("PREIMAGE", &hex_literal(&target))
        .rejects();
}

#[test]
fn witness_must_be_exactly_32_bytes() {
    let preimage = [0x77u8; 32];
    for hex_digits in [62usize, 66] {
        let bad = format!("0x{}", "77".repeat(hex_digits / 2));
        let result = spend(&preimage).witness("PREIMAGE", &bad).run();
        let err = result.expect_err("a non-32-byte witness must not be accepted");
        assert_eq!(err.stage, "witness", "wrong stage for {hex_digits} digits: {}", err.message);
    }
}
