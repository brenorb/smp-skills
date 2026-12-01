mod common;
use common::{Input, Output, Spend, Tx, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Test key 1 (secret 1, x-only 79be667e...) is the key whose SHA256 is the fixed
// literal 132f39a9...; the source is used unchanged.
fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("PUBLIC_KEY", "@PK1").witness("SIGNATURE", "@SIG1")
}

/// The signature commits to `base`; the program executes `changed`. Must reject.
fn signature_covers(base: Tx, changed: Tx) {
    spend().signed_tx(base).tx(changed).rejects();
}

// ---- acceptance -------------------------------------------------------------

#[test]
fn fixed_key_with_valid_signature_accepts() {
    spend().accepts();
}

#[test]
fn key_with_valid_signature_accepts_for_other_transactions() {
    spend().tx(Tx { version: 1, ..Default::default() }).accepts();
    spend().tx(Tx { version: 3, ..Default::default() }).accepts();
    spend().tx(Tx::locktime(1_000)).accepts();
    spend().tx(Tx::locktime(500_000_001)).accepts();
    spend().tx(Tx::sequence(0)).accepts();
    spend().tx(Tx::sequence(0xffff_ffff)).accepts();
    spend().tx(Tx { outputs: vec![Output::fee(100_000)], ..Default::default() }).accepts();
    spend()
        .tx(Tx { outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)], ..Default::default() })
        .accepts();
    let two_inputs = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], vout: 3, ..Default::default() }],
        ..Default::default()
    };
    spend().tx(two_inputs).accepts();
    let annexed = Tx {
        inputs: vec![Input { annex: Some(vec![1, 2, 3]), ..Default::default() }],
        ..Default::default()
    };
    spend().tx(annexed).accepts();
}

// ---- rejection: key authorization ---------------------------------------------

#[test]
fn other_key_with_its_own_valid_signature_rejects() {
    // Key 2 signs validly, but its hash is not the fixed hash.
    spend().witness("PUBLIC_KEY", "@PK2").witness("SIGNATURE", "@SIG2").rejects();
}

#[test]
fn key_with_hash_mismatch_rejects_even_if_signature_valid() {
    spend().witness("PUBLIC_KEY", "@PK3").witness("SIGNATURE", "@SIG3").rejects();
    spend().witness("PUBLIC_KEY", "@PK8").witness("SIGNATURE", "@SIG8").rejects();
}

#[test]
fn zero_key_rejects() {
    // @INVALID is a 64-byte signature literal; a 32-byte zero key is written out.
    let zero_key = format!("0x{}", "00".repeat(32));
    spend().witness("PUBLIC_KEY", &zero_key).witness("SIGNATURE", "@SIG1").rejects();
}

// ---- rejection: signature ----------------------------------------------------

#[test]
fn fixed_key_with_signature_from_other_key_rejects() {
    spend().witness("SIGNATURE", "@SIG2").rejects();
    spend().witness("SIGNATURE", "@SIG3").rejects();
}

#[test]
fn fixed_key_with_invalid_signature_rejects() {
    spend().witness("SIGNATURE", "@INVALID").rejects();
}

#[test]
fn fixed_key_with_signature_over_other_message_rejects() {
    spend()
        .witness("SIGNATURE", "@MSG1")
        .message(|_| sha256(b"not the native transaction digest"))
        .rejects();
}

#[test]
fn missing_signature_fails_before_execution() {
    let failure = Spend::new(SOURCE)
        .witness("PUBLIC_KEY", "@PK1")
        .run()
        .expect_err("a missing witness must not authorize");
    assert_eq!(failure.stage, "satisfaction", "unexpected failure: {failure:?}");
}

// ---- signature coverage: the signed digest must commit to each field ------------

#[test]
fn signature_covers_version() {
    signature_covers(Tx::default(), Tx { version: 1, ..Default::default() });
}

#[test]
fn signature_covers_locktime() {
    signature_covers(Tx::default(), Tx::locktime(5));
}

#[test]
fn signature_covers_sequence() {
    signature_covers(Tx::default(), Tx::sequence(0));
}

#[test]
fn signature_covers_annex() {
    let annexed = Tx {
        inputs: vec![Input { annex: Some(vec![1, 2, 3]), ..Default::default() }],
        ..Default::default()
    };
    signature_covers(Tx::default(), annexed);
}

#[test]
fn signature_covers_input_outpoint() {
    let other = Tx { inputs: vec![Input { vout: 1, ..Default::default() }], ..Default::default() };
    signature_covers(Tx::default(), other);
}

#[test]
fn signature_covers_input_amount() {
    let other = Tx { inputs: vec![Input { amount: 100_001, ..Default::default() }], ..Default::default() };
    signature_covers(Tx::default(), other);
}

#[test]
fn signature_covers_input_script() {
    let other = Tx { inputs: vec![Input { script: vec![0x52], ..Default::default() }], ..Default::default() };
    signature_covers(Tx::default(), other);
}

#[test]
fn signature_covers_extra_input() {
    let more = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    signature_covers(Tx::default(), more);
}

#[test]
fn signature_covers_output_amount() {
    let changed = Tx {
        outputs: vec![Output { amount: 98_000, ..Default::default() }, Output::fee(2_000)],
        ..Default::default()
    };
    signature_covers(Tx::default(), changed);
}

#[test]
fn signature_covers_output_script() {
    let changed = Tx {
        outputs: vec![Output { script: vec![0x53], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    signature_covers(Tx::default(), changed);
}

#[test]
fn signature_covers_output_asset() {
    let changed = Tx {
        outputs: vec![Output { asset: [2; 32], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    signature_covers(Tx::default(), changed);
}

#[test]
fn signature_covers_output_count() {
    let changed = Tx { outputs: vec![Output::default()], ..Default::default() };
    signature_covers(Tx::default(), changed);
}
