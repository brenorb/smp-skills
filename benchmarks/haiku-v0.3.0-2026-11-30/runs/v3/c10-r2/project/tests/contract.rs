mod common;
use common::{Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// A 32-byte value as a SimplicityHL u256 literal, every byte equal to `byte`.
fn filled(byte: u8) -> String {
    format!("0x{}", hex::encode([byte; 32]))
}

/// A 32-byte value that is zero except for its last byte.
fn last_byte(byte: u8) -> String {
    let mut bytes = [0u8; 32];
    bytes[31] = byte;
    format!("0x{}", hex::encode(bytes))
}

fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
}

// ---------------------------------------------------------------------------
// Rejections by the real program. Each case is a pair the program must refuse.
// `rejects()` fails unless the program itself reports an execution failure.
// ---------------------------------------------------------------------------

#[test]
fn identical_values_are_rejected() {
    // Equal values have equal SHA-256 digests, so only the "must differ" rule can reject them.
    for byte in [0x00u8, 0x01, 0x5a, 0xff] {
        spend().witness("FIRST", &filled(byte)).witness("SECOND", &filled(byte)).rejects();
    }
}

#[test]
fn identical_values_are_rejected_under_any_transaction() {
    let other = Tx { locktime: 500, ..Tx::sequence(0) };
    spend()
        .witness("FIRST", &filled(0x42))
        .witness("SECOND", &filled(0x42))
        .tx(other)
        .rejects();
}

#[test]
fn values_differing_by_one_bit_with_different_digests_are_rejected() {
    // Different values whose SHA-256 digests differ: the digest-equality rule rejects them.
    spend().witness("FIRST", &last_byte(0x00)).witness("SECOND", &last_byte(0x01)).rejects();
    spend().witness("FIRST", &filled(0x11)).witness("SECOND", &filled(0x12)).rejects();
    spend().witness("FIRST", &filled(0x00)).witness("SECOND", &filled(0xff)).rejects();
}

#[test]
fn swapped_order_of_distinct_values_is_still_rejected() {
    spend().witness("FIRST", &filled(0x22)).witness("SECOND", &filled(0x33)).rejects();
    spend().witness("FIRST", &filled(0x33)).witness("SECOND", &filled(0x22)).rejects();
}

// ---------------------------------------------------------------------------
// Malformed witnesses: these must fail before execution, not count as policy rejections.
// ---------------------------------------------------------------------------

#[test]
fn short_witness_is_a_witness_error() {
    let failure = spend()
        .witness("FIRST", "0x00")
        .witness("SECOND", &filled(0x01))
        .run()
        .expect_err("a 1-byte value must not parse as u256");
    assert_eq!(failure.stage, "witness", "unexpected failure: {failure:?}");
}

#[test]
fn missing_second_witness_is_a_satisfaction_error() {
    let failure = spend()
        .witness("FIRST", &filled(0x01))
        .run()
        .expect_err("a missing witness must not satisfy the program");
    assert_eq!(failure.stage, "satisfaction", "unexpected failure: {failure:?}");
}

// ---------------------------------------------------------------------------
// Acceptance.
//
// No practical SHA-256 collision is known, so the real program cannot be given a pair of
// distinct 32-byte values with identical digests. The real acceptance path is therefore NOT
// executed here. The test below only exercises the control flow of the program's acceptance
// branch: the digest function is replaced by a constant in a copy of the source, so every
// distinct pair has equal digests. This is a mutant test, not evidence about the real policy.
// ---------------------------------------------------------------------------

#[test]
fn control_flow_accepts_distinct_values_when_digests_are_equal_mutant() {
    let mutant = SOURCE.replace(
        "let ctx: Ctx8 = jet::sha_256_ctx_8_add_32(ctx, bytes);",
        "let ctx: Ctx8 = jet::sha_256_ctx_8_init();",
    );
    assert_ne!(mutant, SOURCE, "mutation did not apply");

    let mutated = |first: String, second: String| {
        Spend::new(&mutant).witness("FIRST", &first).witness("SECOND", &second)
    };
    mutated(filled(0x11), filled(0x12)).accepts();
    mutated(last_byte(0x00), last_byte(0x01)).accepts();
    // The "must differ" rule still applies in the mutant.
    mutated(filled(0x11), filled(0x11)).rejects();
}
