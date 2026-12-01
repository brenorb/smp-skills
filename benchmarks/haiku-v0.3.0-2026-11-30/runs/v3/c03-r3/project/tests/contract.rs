mod common;
use common::{Input, Output, Spend, Tx, pubkey, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

// The fixed keys from the request, exactly as they appear in contract.simf.
const KEY_A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const KEY_B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const KEY_C: &str = "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9";

/// Test-only copy of the source. Key A is the generator point, which is test secret 1, so it
/// can be signed for directly. The fixture cannot sign for B or C, so for execution tests those
/// literals are replaced by test keys 2 and 3. The real literals are covered by the tests on
/// `SOURCE` below.
fn test_source() -> String {
    SOURCE.replace(KEY_B, &pubkey(2)).replace(KEY_C, &pubkey(3))
}

/// Witness slots in order A, B, C. Each is "None", "Some(@SIGn)", or "Some(@INVALID)".
fn spend(source: &str, a: &str, b: &str, c: &str) -> Spend<'static> {
    Spend::new(source).witness("SIG_A", a).witness("SIG_B", b).witness("SIG_C", c)
}

// ---- Acceptance: exactly two valid signatures ----

#[test]
fn key_a_and_key_b_accept() {
    spend(&test_source(), "Some(@SIG1)", "Some(@SIG2)", "None").accepts();
}

#[test]
fn key_a_and_key_c_accept() {
    spend(&test_source(), "Some(@SIG1)", "None", "Some(@SIG3)").accepts();
}

#[test]
fn key_b_and_key_c_accept() {
    spend(&test_source(), "None", "Some(@SIG2)", "Some(@SIG3)").accepts();
}

#[test]
fn real_key_a_is_test_secret_one() {
    assert_eq!(pubkey(1), KEY_A);
}

// ---- Rejection: wrong number of present signatures ----

#[test]
fn zero_signatures_reject() {
    spend(&test_source(), "None", "None", "None").rejects();
}

#[test]
fn one_signature_rejects_in_each_slot() {
    let src = test_source();
    spend(&src, "Some(@SIG1)", "None", "None").rejects();
    spend(&src, "None", "Some(@SIG2)", "None").rejects();
    spend(&src, "None", "None", "Some(@SIG3)").rejects();
}

#[test]
fn three_valid_signatures_reject() {
    spend(&test_source(), "Some(@SIG1)", "Some(@SIG2)", "Some(@SIG3)").rejects();
}

// ---- Rejection: invalid present signatures ----

#[test]
fn two_valid_plus_invalid_third_rejects() {
    let src = test_source();
    spend(&src, "Some(@SIG1)", "Some(@SIG2)", "Some(@INVALID)").rejects();
    spend(&src, "Some(@SIG1)", "Some(@INVALID)", "Some(@SIG3)").rejects();
    spend(&src, "Some(@INVALID)", "Some(@SIG2)", "Some(@SIG3)").rejects();
}

#[test]
fn two_present_with_one_invalid_rejects() {
    let src = test_source();
    spend(&src, "Some(@SIG1)", "Some(@INVALID)", "None").rejects();
    spend(&src, "Some(@INVALID)", "None", "Some(@SIG3)").rejects();
    spend(&src, "None", "Some(@INVALID)", "Some(@INVALID)").rejects();
}

#[test]
fn signature_in_wrong_slot_rejects() {
    let src = test_source();
    // Key 2 (B) signed for slot A, key 1 (A) signed for slot B.
    spend(&src, "Some(@SIG2)", "Some(@SIG1)", "None").rejects();
    // Key 3 (C) signed for slot A and key 2 (B) for slot C.
    spend(&src, "Some(@SIG3)", "None", "Some(@SIG2)").rejects();
    // Key 1 (A) signed for slot C, which expects key 3.
    spend(&src, "None", "Some(@SIG2)", "Some(@SIG1)").rejects();
}

#[test]
fn signature_over_other_digest_rejects() {
    spend(&test_source(), "Some(@MSG1)", "Some(@SIG2)", "None")
        .message(|_| sha256(b"some other message"))
        .rejects();
}

// ---- Exhaustive: every combination of {absent, valid, invalid} per slot ----

#[test]
fn all_27_slot_combinations() {
    let src = test_source();
    let text = |state: u32, signer: u32| match state {
        0 => "None".to_string(),
        1 => format!("Some(@SIG{signer})"),
        _ => "Some(@INVALID)".to_string(),
    };
    for code in 0..27u32 {
        let states = [code % 3, (code / 3) % 3, code / 9];
        let (a, b, c) = (text(states[0], 1), text(states[1], 2), text(states[2], 3));
        let valid = states.iter().filter(|&&s| s == 1).count();
        let any_invalid = states.iter().any(|&s| s == 2);
        let expect_accept = !any_invalid && valid == 2;
        let result = spend(&src, &a, &b, &c).run();
        match (expect_accept, result) {
            (true, Err(e)) => panic!("[{a}, {b}, {c}] expected accept, failed at {}: {}", e.stage, e.message),
            (false, Ok(())) => panic!("[{a}, {b}, {c}] expected reject, but accepted"),
            (false, Err(e)) => assert_eq!(e.stage, "execution", "[{a}, {b}, {c}] rejected for wrong reason: {}", e.message),
            (true, Ok(())) => {}
        }
    }
}

// ---- Transaction binding: signatures cover the whole transaction ----

#[test]
fn signatures_reject_when_transaction_changes() {
    let src = test_source();
    let signed = Tx::default();
    let changed_outputs = Tx { outputs: vec![Output::fee(98_000)], ..Default::default() };
    let changed_locktime = Tx { locktime: 5, ..Default::default() };
    let changed_sequence = Tx::sequence(0);
    let changed_version = Tx { version: 1, ..Default::default() };
    let extra_input = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    for changed in [changed_outputs, changed_locktime, changed_sequence, changed_version, extra_input] {
        spend(&src, "Some(@SIG1)", "Some(@SIG2)", "None")
            .signed_tx(signed.clone())
            .tx(changed)
            .rejects();
    }
}

#[test]
fn signatures_accept_when_signed_transaction_is_the_executed_one() {
    let src = test_source();
    let changed_outputs = Tx { outputs: vec![Output::fee(98_000)], ..Default::default() };
    spend(&src, "Some(@SIG1)", "Some(@SIG2)", "None").tx(changed_outputs).accepts();
    spend(&src, "Some(@SIG1)", "None", "Some(@SIG3)").tx(Tx::locktime(5)).accepts();
}

// ---- Real literals from contract.simf (B and C cannot be signed here) ----

#[test]
fn real_literals_reject_signatures_from_other_keys() {
    // Key 1 is the correct signer for slot A but cannot satisfy the real B or C literals.
    spend(SOURCE, "Some(@SIG1)", "Some(@SIG1)", "None").rejects();
    spend(SOURCE, "Some(@SIG1)", "None", "Some(@SIG1)").rejects();
    spend(SOURCE, "None", "Some(@SIG1)", "Some(@SIG1)").rejects();
}

#[test]
fn real_literals_reject_zero_one_and_three_signatures() {
    spend(SOURCE, "None", "None", "None").rejects();
    spend(SOURCE, "Some(@SIG1)", "None", "None").rejects();
    spend(SOURCE, "Some(@SIG1)", "Some(@SIG1)", "Some(@SIG1)").rejects();
}
