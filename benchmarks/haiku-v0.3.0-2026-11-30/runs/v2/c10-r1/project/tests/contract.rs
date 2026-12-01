mod common;
use common::{Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// A 32-byte value as a SimplicityHL u256 literal, every byte equal to `b`.
fn value(b: u8) -> String {
    format!("0x{}", hex::encode([b; 32]))
}

fn spend<'a>(a: &str, b: &str) -> Spend<'a> {
    Spend::new(SOURCE).witness("VALUE_A", a).witness("VALUE_B", b)
}

/// A few transaction shapes that the challenge does not constrain.
fn tx_variants() -> Vec<Tx> {
    vec![
        Tx::default(),
        Tx::locktime(500),
        Tx::sequence(0),
        Tx { version: 1, ..Default::default() },
        Tx { outputs: vec![common::Output::fee(100_000)], ..Default::default() },
        Tx {
            inputs: vec![common::Input::default(), common::Input { txid: [9; 32], ..Default::default() }],
            index: 1,
            ..Default::default()
        },
    ]
}

// ---- Real program: rejection cases ------------------------------------------------------

#[test]
fn equal_values_reject_for_every_transaction() {
    // Equal values have equal digests, so only the "must differ" check can reject here.
    for b in [0x00, 0x01, 0x7f, 0xff] {
        for tx in tx_variants() {
            spend(&value(b), &value(b)).tx(tx).rejects();
        }
    }
}

#[test]
fn distinct_values_with_different_digests_reject() {
    // Values differ, so only the digest-equality check can reject here.
    spend(&value(1), &value(2)).rejects();
    spend(&value(2), &value(1)).rejects();
    spend(&value(0x00), &value(0xff)).tx(Tx::locktime(7)).rejects();
}

#[test]
fn one_bit_difference_rejects() {
    let a = value(0x55);
    let mut bytes = [0x55u8; 32];
    bytes[31] ^= 0x01;
    let b = format!("0x{}", hex::encode(bytes));
    spend(&a, &b).rejects();
}

#[test]
fn wrong_length_witness_is_not_a_valid_spend() {
    // 31 bytes: the witness must be a u256, so this fails before execution.
    let short = format!("0x{}", hex::encode([0x01u8; 31]));
    let failure = spend(&short, &value(2)).run().expect_err("31-byte witness must not be accepted");
    assert_eq!(failure.stage, "witness", "unexpected failure: {failure:?}");
}

#[test]
fn missing_witness_is_not_a_valid_spend() {
    let failure = Spend::new(SOURCE)
        .witness("VALUE_A", &value(1))
        .run()
        .expect_err("a missing witness must not be accepted");
    assert_eq!(failure.stage, "satisfaction", "unexpected failure: {failure:?}");
}

// ---- Acceptance path ---------------------------------------------------------------------
//
// No practical pair of distinct 32-byte values with equal SHA-256 is known, so the real
// program cannot be driven to acceptance here. The acceptance logic is exercised instead on a
// mutated copy whose digest ignores its input (the SHA-256 update is removed, so every value
// hashes to the same constant). In that copy, distinct values satisfy both checks. The real
// program's SHA-256 comparison is covered only by the rejection tests above.

fn constant_digest_source() -> String {
    let mutated = SOURCE.replace("jet::sha_256_ctx_8_add_32(ctx, bytes)", "ctx");
    assert_ne!(mutated, SOURCE, "mutation did not apply");
    mutated
}

#[test]
fn mutant_accepts_distinct_values_with_equal_digests_for_every_transaction() {
    let source = constant_digest_source();
    for tx in tx_variants() {
        Spend::new(&source)
            .witness("VALUE_A", &value(1))
            .witness("VALUE_B", &value(2))
            .tx(tx)
            .accepts();
    }
}

#[test]
fn mutant_rejects_equal_values_even_with_equal_digests() {
    let source = constant_digest_source();
    Spend::new(&source).witness("VALUE_A", &value(3)).witness("VALUE_B", &value(3)).rejects();
}
