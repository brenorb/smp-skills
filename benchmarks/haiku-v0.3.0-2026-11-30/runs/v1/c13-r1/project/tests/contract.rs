mod common;
use common::{Failure, Tx, evaluate};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Requested deployment key (literal instance of param::KEY).
const REQUESTED_KEY: &str = "0x9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964";
/// Unix time anchoring the fee ceiling.
const EPOCH: u32 = 1734967235;

/// The real contract source with its signature check removed (its key param, witness
/// and bip_0340_verify line). Everything else -- output0 existence, effective lock time,
/// the 32/64-bit ceiling arithmetic and the native fee comparison -- is the real code.
/// Used only because the offline harness cannot produce a signature over the custom
/// digest (see the limitation note in the report).
fn timing_fee_variant() -> String {
    let s = SOURCE
        .replace("    let key: Pubkey = param::KEY;\n", "")
        .replace("    let sig: Signature = witness::SIG;\n", "")
        .replace(
            "    jet::bip_0340_verify((key, signed_message(transaction_commitment())), sig);\n",
            "",
        );
    assert!(!s.contains("bip_0340_verify((key") && !s.contains("let sig: Signature"));
    assert!(!s.contains("let key: Pubkey"));
    s
}

fn run_variant(tx: Tx) -> Result<(), Failure> {
    evaluate(&timing_fee_variant(), &[], &[], tx)
}

fn accept(tx: Tx) {
    if let Err(e) = run_variant(tx) {
        panic!("expected acceptance for {tx:?}, got {e:?}");
    }
}

fn reject(tx: Tx) {
    match run_variant(tx) {
        Ok(()) => panic!("expected rejection for {tx:?}"),
        Err(e) => assert_eq!(e.stage, "execution", "unexpected failure stage: {e:?}"),
    }
}

fn at(locktime: u32) -> Tx {
    Tx {
        locktime,
        ..Tx::default()
    }
}

// ---- The real contract (requested key), signature path ---------------------------

#[test]
fn real_contract_compiles_with_requested_key_literal() {
    // Instantiation with the requested key must compile and typecheck.
    let e = evaluate(
        SOURCE,
        &[("KEY", REQUESTED_KEY)],
        &[("SIG", "@INVALID")],
        at(EPOCH),
    )
    .expect_err("zero signature must not verify");
    assert_ne!(e.stage, "compilation", "{e:?}");
    assert_ne!(e.stage, "arguments", "{e:?}");
}

#[test]
fn requested_key_rejects_fixture_key_signature() {
    // The requested key's secret is not held here; a signature from another key must fail.
    let e = evaluate(
        SOURCE,
        &[("KEY", REQUESTED_KEY)],
        &[("SIG", "@SIG1")],
        at(EPOCH),
    )
    .expect_err("fixture-key signature must not satisfy the requested key");
    assert_eq!(e.stage, "execution", "{e:?}");
}

#[test]
fn requested_key_rejects_zero_signature() {
    let e = evaluate(
        SOURCE,
        &[("KEY", REQUESTED_KEY)],
        &[("SIG", "@INVALID")],
        at(EPOCH),
    )
    .expect_err("zero signature must reject");
    assert_eq!(e.stage, "execution", "{e:?}");
}

#[test]
fn missing_signature_witness_fails_satisfaction() {
    let e = evaluate(SOURCE, &[("KEY", REQUESTED_KEY)], &[], at(EPOCH))
        .expect_err("no witness");
    assert_eq!(e.stage, "satisfaction", "{e:?}");
}

#[test]
fn signature_over_native_sig_all_hash_is_rejected() {
    // A valid BIP340 signature by a fixture key over sig_all_hash is not the custom digest.
    let e = evaluate(SOURCE, &[("KEY", "@PK1")], &[("SIG", "@SIG1")], at(EPOCH))
        .expect_err("sig_all_hash signature must not satisfy the custom digest");
    assert_eq!(e.stage, "execution", "{e:?}");
}

// ---- Timing/fee logic, via the signature-free variant ----------------------------

#[test]
fn time_below_epoch_borrows_and_rejects() {
    reject(at(EPOCH - 1));
}

#[test]
fn time_far_below_epoch_with_zero_fee_rejects() {
    reject(Tx {
        locktime: 1_700_000_000,
        fee_native: Some(0),
        ..Tx::default()
    });
}

#[test]
fn height_range_locktime_is_not_a_time_and_rejects() {
    // 499_999_999 is a block height: effective absolute time is zero, which borrows.
    reject(at(499_999_999));
}

#[test]
fn final_sequence_disables_lock_time_and_rejects() {
    reject(Tx {
        locktime: EPOCH + 1_000,
        sequence: 0xffffffff,
        fee_native: Some(0),
        ..Tx::default()
    });
}

#[test]
fn nonfinal_sequence_activates_lock_time() {
    accept(Tx {
        locktime: EPOCH + 1_000,
        sequence: 0xfffffffd,
        fee_native: Some(999),
        ..Tx::default()
    });
}

#[test]
fn fee_just_below_ceiling_at_epoch_accepts() {
    accept(Tx {
        fee_native: Some(999),
        ..at(EPOCH)
    });
}

#[test]
fn fee_equal_to_ceiling_at_epoch_rejects() {
    reject(Tx {
        fee_native: Some(1_000),
        ..at(EPOCH)
    });
}

#[test]
fn fee_above_ceiling_at_epoch_rejects() {
    reject(Tx {
        fee_native: Some(5_000),
        ..at(EPOCH)
    });
}

#[test]
fn ceiling_grows_by_one_per_second() {
    accept(Tx {
        fee_native: Some(1_000),
        ..at(EPOCH + 1)
    });
    reject(Tx {
        fee_native: Some(1_001),
        ..at(EPOCH + 1)
    });
}

#[test]
fn ceiling_at_maximum_lock_time_uses_64_bits() {
    // elapsed = 0xFFFFFFFF - EPOCH = 2_560_000_060; ceiling = 2_560_001_060.
    accept(Tx {
        fee_native: Some(2_560_001_059),
        ..at(0xffffffff)
    });
    reject(Tx {
        fee_native: Some(2_560_001_060),
        ..at(0xffffffff)
    });
}

#[test]
fn elapsed_with_bit31_set_is_zero_extended() {
    // elapsed = 2^31 exactly (bit 31 set): ceiling = 2^31 + 1000. A sign-extending
    // widening would make this ceiling huge and accept everything.
    let t = EPOCH + 0x8000_0000;
    accept(Tx {
        fee_native: Some(2_147_484_647),
        ..at(t)
    });
    reject(Tx {
        fee_native: Some(2_147_484_648),
        ..at(t)
    });
}

#[test]
fn no_fee_output_accepts_at_epoch() {
    accept(at(EPOCH));
}

#[test]
fn other_asset_fee_is_excluded_from_ceiling() {
    accept(Tx {
        fee_other: Some(10_000_000_000),
        ..at(EPOCH)
    });
    accept(Tx {
        fee_native: Some(999),
        fee_other: Some(10_000_000_000),
        ..at(EPOCH)
    });
}

#[test]
fn missing_output0_rejects() {
    reject(Tx {
        no_output0: true,
        ..at(EPOCH)
    });
}
