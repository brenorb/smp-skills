mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Sender A and recipient B as fixed in the source.
const A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

/// Cooperation: sender A (@SIG1) and recipient B (@SIG2) both sign.
fn coop<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("SENDER_SIG", "@SIG1").witness("RECIPIENT_SIG", "Some(@SIG2)")
}

/// Recovery: sender A (@SIG1) signs, recipient witness omitted as None.
fn recover<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("SENDER_SIG", "@SIG1").witness("RECIPIENT_SIG", "None")
}

fn with_locktime(locktime: u32) -> Tx {
    Tx::locktime(locktime)
}

fn final_input_tx(locktime: u32) -> Tx {
    Tx { locktime, inputs: vec![Input { sequence: 0xffff_ffff, ..Default::default() }], ..Default::default() }
}

#[test]
fn literals_match_test_keys() {
    assert_eq!(A, common::pubkey(1));
    assert_eq!(B, common::pubkey(2));
}

// ---- Cooperation: both signatures, no time restriction ----

#[test]
fn cooperation_accepts_default_tx() {
    coop().accepts();
}

#[test]
fn cooperation_accepts_without_any_lock() {
    coop().tx(final_input_tx(0)).accepts();
    coop().tx(with_locktime(0)).accepts();
}

#[test]
fn cooperation_accepts_below_recovery_height() {
    coop().tx(with_locktime(999)).accepts();
    coop().tx(with_locktime(1)).accepts();
}

#[test]
fn cooperation_accepts_at_and_above_recovery_height() {
    coop().tx(with_locktime(1000)).accepts();
    coop().tx(with_locktime(1_000_000)).accepts();
    coop().tx(with_locktime(499_999_999)).accepts();
}

#[test]
fn cooperation_accepts_time_locktime() {
    coop().tx(with_locktime(500_000_000)).accepts();
}

#[test]
fn cooperation_accepts_unrestricted_shape_changes() {
    // Version, outputs and extra inputs are not restricted by the request.
    let changed = Tx {
        version: 1,
        outputs: vec![Output::default(), Output { amount: 5, script: vec![0x53], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    coop().tx(changed).accepts();
    let more_inputs = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    coop().tx(more_inputs).accepts();
}

#[test]
fn cooperation_rejects_recipient_sig_from_sender_key() {
    // Present signature must verify under B, not A.
    coop().witness("RECIPIENT_SIG", "Some(@SIG1)").rejects();
}

#[test]
fn cooperation_rejects_invalid_recipient_sig() {
    coop().witness("RECIPIENT_SIG", "Some(@INVALID)").rejects();
}

#[test]
fn cooperation_rejects_invalid_sender_sig() {
    coop().witness("SENDER_SIG", "@INVALID").rejects();
}

#[test]
fn cooperation_rejects_sender_sig_from_recipient_key() {
    coop().witness("SENDER_SIG", "@SIG2").witness("RECIPIENT_SIG", "Some(@SIG2)").rejects();
}

#[test]
fn cooperation_rejects_swapped_signatures() {
    coop().witness("SENDER_SIG", "@SIG2").witness("RECIPIENT_SIG", "Some(@SIG1)").rejects();
}

#[test]
fn cooperation_signature_covers_outputs() {
    let changed = Tx { outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)], ..Default::default() };
    coop().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn cooperation_signature_covers_locktime() {
    coop().signed_tx(Tx::default()).tx(with_locktime(1000)).rejects();
}

// ---- Recovery: sender signature and effective lock height >= 1000 ----

#[test]
fn recovery_accepts_at_boundary() {
    recover().tx(with_locktime(1000)).accepts();
}

#[test]
fn recovery_accepts_above_boundary() {
    recover().tx(with_locktime(1001)).accepts();
    recover().tx(with_locktime(499_999_999)).accepts();
}

#[test]
fn recovery_accepts_when_another_input_is_nonfinal() {
    // Effective lock height is set by the transaction, so a nonfinal sibling input suffices.
    let tx = Tx {
        locktime: 1000,
        inputs: vec![Input { sequence: 0xffff_ffff, ..Default::default() }, Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    recover().tx(tx).accepts();
}

#[test]
fn recovery_accepts_unrestricted_shape_changes() {
    let changed = Tx {
        version: 1,
        locktime: 2000,
        outputs: vec![Output { amount: 1, script: vec![0x53], ..Default::default() }, Output::fee(99_999)],
        ..Default::default()
    };
    recover().tx(changed).accepts();
}

#[test]
fn recovery_rejects_below_boundary() {
    recover().tx(with_locktime(999)).rejects();
    recover().tx(with_locktime(1)).rejects();
}

#[test]
fn recovery_rejects_zero_locktime() {
    recover().tx(Tx::default()).rejects();
}

#[test]
fn recovery_rejects_final_sequences() {
    // All inputs final: effective lock height is zero.
    recover().tx(final_input_tx(1000)).rejects();
    recover().tx(final_input_tx(5000)).rejects();
}

#[test]
fn recovery_rejects_time_locktime() {
    // Time-based locktime yields effective height zero.
    recover().tx(with_locktime(500_000_000)).rejects();
    recover().tx(with_locktime(500_000_001)).rejects();
}

#[test]
fn recovery_rejects_invalid_sender_sig() {
    recover().witness("SENDER_SIG", "@INVALID").tx(with_locktime(1000)).rejects();
}

#[test]
fn recovery_rejects_recipient_key_as_sender() {
    recover().witness("SENDER_SIG", "@SIG2").tx(with_locktime(1000)).rejects();
}

#[test]
fn recovery_signature_covers_outputs() {
    let changed = Tx {
        locktime: 1000,
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    recover().signed_tx(with_locktime(1000)).tx(changed).rejects();
}

// ---- Witness shape ----

#[test]
fn missing_sender_sig_fails_at_satisfaction() {
    let failure = Spend::new(SOURCE).witness("RECIPIENT_SIG", "None").run().expect_err("must fail");
    assert_eq!(failure.stage, "satisfaction", "unexpected failure: {failure:?}");
}

#[test]
fn missing_recipient_option_fails_at_satisfaction() {
    let failure = Spend::new(SOURCE).witness("SENDER_SIG", "@SIG1").run().expect_err("must fail");
    assert_eq!(failure.stage, "satisfaction", "unexpected failure: {failure:?}");
}
