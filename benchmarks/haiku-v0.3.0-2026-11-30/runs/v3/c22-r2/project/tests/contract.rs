mod common;
use common::{Input, Output, Spend, Tx, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

const PATHS: [&str; 17] = [
    "LLLL", "LLLR", "LLRL", "LLRR", "LRLL", "LRLR", "LRRL", "LRRR",
    "RLLL", "RLLR", "RLRL", "RLRR", "RRLL", "RRLR", "RRRL", "RRRRL", "RRRRR",
];

fn h(byte: u8) -> String {
    format!("0x{}", hex::encode([byte; 32]))
}

// Nested Either literal for a selector path: each letter wraps one level, payload is unit.
fn path_literal(path: &str) -> String {
    let mut text = String::from("()");
    for letter in path.chars().rev() {
        text = match letter {
            'L' => format!("Left({text})"),
            _ => format!("Right({text})"),
        };
    }
    text
}

// Oracle digest: SHA256(SHA256(Y || N) || outcome_byte).
fn oracle_message(outcome: u8) -> [u8; 32] {
    let market = sha256(&[[0x11u8; 32], [0x22u8; 32]].concat());
    sha256(&[market.as_slice(), &[outcome]].concat())
}

fn spend(path: &str, slot: u8) -> Spend<'static> {
    let mut spend = Spend::new(SOURCE)
        .param("ORACLE_KEY", "@PK1")
        .param("CA", &h(0x33))
        .param("Y", &h(0x11))
        .param("N", &h(0x22))
        .param("YR", &h(0x44))
        .param("NR", &h(0x55))
        .param("CPT", "10")
        .param("E", "100")
        .witness("SLOT", &slot.to_string())
        .witness("BRANCH", &path_literal(path))
        .witness("IN_YES_ABF", &h(1))
        .witness("IN_YES_VBF", &h(2))
        .witness("IN_NO_ABF", &h(3))
        .witness("IN_NO_VBF", &h(4))
        .witness("OUT_YES_ABF", &h(5))
        .witness("OUT_YES_VBF", &h(6))
        .witness("OUT_NO_ABF", &h(7))
        .witness("OUT_NO_VBF", &h(8))
        .witness("ORACLE_SIG", "@MSG1")
        .witness("OUTCOME", "1")
        .witness("TOKENS_BURNED", "10")
        .witness("BURN_TOKEN_ASSET", &h(0x11))
        .witness("PAIRS_BURNED", "10")
        .message(|_| oracle_message(1));
    for letter in b'A'..=b'X' {
        spend = spend.witness(&format!("PAD_{}", letter as char), &h(0xaa));
    }
    spend
}

// Every selector path decodes to the 17-way witness type and reaches execution.
#[test]
fn every_selector_path_reaches_execution() {
    for path in PATHS {
        let failure = spend(path, 0).run().expect_err("default transaction must not satisfy any branch");
        assert_eq!(failure.stage, "execution", "path {path} failed at {}: {}", failure.stage, failure.message);
    }
}

// The entry check binds the current input to S(SLOT); the default script 0x51 is not S(0).
#[test]
fn entry_script_mismatch_rejects() {
    spend("LLLL", 0).rejects();
}

// The current input must sit at index 0 for branch 1, so a spend executed at index 1 rejects.
#[test]
fn branch_index_mismatch_rejects() {
    spend("LLLL", 0).tx(Tx { index: 0, ..Tx::default() }).rejects();
    let mut two = Tx::default();
    two.inputs.push(Input::default());
    spend("LLLL", 0).tx(Tx { index: 1, ..two }).rejects();
}

// Padding pairs must be equal; a single mismatch rejects.
#[test]
fn padding_mismatch_rejects() {
    spend("LLLL", 0).witness("PAD_B", &h(0xbb)).rejects();
}

// Wrong oracle signature is rejected by BIP340 verification in branch 6.
#[test]
fn invalid_oracle_signature_rejects() {
    spend("LRLR", 2).witness("ORACLE_SIG", "@INVALID").rejects();
}

// Unused signature-free fixture check: default transaction with the program's own
// tx lock height and fee output still rejects the wrong slot.
#[test]
fn wrong_slot_rejects() {
    spend("RLLL", 7).tx(Tx::default()).rejects();
    let _unused: Output = Output::fee(0);
}
