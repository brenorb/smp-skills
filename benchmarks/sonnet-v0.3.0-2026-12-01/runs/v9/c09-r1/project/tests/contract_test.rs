mod common;
use common::{pubkey, Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

const INHERIT_DELAY: u32 = 25920;

fn inherit(sig: &str) -> Spend<'static> {
    Spend::new(SOURCE).witness("ACTION", &format!("Left({sig})"))
}
fn cold(sig: &str) -> Spend<'static> {
    Spend::new(SOURCE).witness("ACTION", &format!("Right(Left({sig}))"))
}
fn refresh(sig: &str) -> Spend<'static> {
    Spend::new(SOURCE).witness("ACTION", &format!("Right(Right({sig}))"))
}

fn delayed(seq: u32) -> Tx {
    Tx::sequence(seq)
}

/// Default input script is [0x51]; output0 keeps it, output1 is a fee.
fn refresh_tx() -> Tx {
    Tx {
        outputs: vec![Output { script: vec![0x51], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    }
}

#[test]
fn fixed_keys_are_test_secrets_1_2_3() {
    assert_eq!(pubkey(1), "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
    assert_eq!(pubkey(2), "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5");
    assert_eq!(pubkey(3), "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9");
}

// ---------------- inheritance (A) ----------------

#[test]
fn inherit_accepts_at_boundary_and_above() {
    inherit("@SIG1").tx(delayed(INHERIT_DELAY)).accepts();
    inherit("@SIG1").tx(delayed(INHERIT_DELAY + 1)).accepts();
    inherit("@SIG1").tx(delayed(0xffff)).accepts();
    // bits other than 31/22/low16 are not restricted
    inherit("@SIG1").tx(delayed(0x0001_0000 | INHERIT_DELAY)).accepts();
    inherit("@SIG1").tx(Tx { version: 3, ..delayed(INHERIT_DELAY) }).accepts();
}

#[test]
fn inherit_rejects_short_delay() {
    inherit("@SIG1").tx(delayed(INHERIT_DELAY - 1)).rejects();
    inherit("@SIG1").tx(delayed(0)).rejects();
}

#[test]
fn inherit_rejects_version_below_2() {
    inherit("@SIG1").tx(Tx { version: 1, ..delayed(INHERIT_DELAY) }).rejects();
    inherit("@SIG1").tx(Tx { version: 0, ..delayed(INHERIT_DELAY) }).rejects();
}

#[test]
fn inherit_rejects_bit22_time_unit() {
    inherit("@SIG1").tx(delayed(0x0040_0000 | INHERIT_DELAY)).rejects();
}

#[test]
fn inherit_rejects_bit31_disable() {
    inherit("@SIG1").tx(delayed(0x8000_0000 | INHERIT_DELAY)).rejects();
    inherit("@SIG1").tx(Tx::default()).rejects(); // 0xfffffffe
}

#[test]
fn inherit_uses_current_input_not_aggregate() {
    let other_has_delay = Tx {
        inputs: vec![
            Input { sequence: 0, ..Default::default() },
            Input { txid: [9; 32], sequence: INHERIT_DELAY, ..Default::default() },
        ],
        index: 0,
        ..Default::default()
    };
    inherit("@SIG1").tx(other_has_delay.clone()).rejects();
    // the same transaction executed for input 1 (which carries the delay) passes
    inherit("@SIG1").tx(Tx { index: 1, ..other_has_delay }).accepts();
}

#[test]
fn inherit_requires_key_a() {
    inherit("@SIG2").tx(delayed(INHERIT_DELAY)).rejects();
    inherit("@SIG3").tx(delayed(INHERIT_DELAY)).rejects();
    inherit("@INVALID").tx(delayed(INHERIT_DELAY)).rejects();
}

#[test]
fn inherit_signature_covers_sequence() {
    inherit("@SIG1")
        .signed_tx(delayed(INHERIT_DELAY))
        .tx(delayed(INHERIT_DELAY + 1))
        .rejects();
}

// ---------------- cold (B) ----------------

#[test]
fn cold_accepts_without_other_constraints() {
    cold("@SIG2").accepts();
    cold("@SIG2").tx(Tx { version: 1, ..Tx::sequence(0) }).accepts();
    cold("@SIG2").tx(refresh_tx()).accepts();
    let many = Tx {
        outputs: vec![Output::default(), Output { amount: 5, ..Default::default() }, Output::fee(10)],
        ..Default::default()
    };
    cold("@SIG2").tx(many).accepts();
}

#[test]
fn cold_requires_key_b() {
    cold("@SIG1").rejects();
    cold("@SIG3").rejects();
    cold("@INVALID").rejects();
}

#[test]
fn cold_signature_covers_outputs() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    cold("@SIG2").signed_tx(Tx::default()).tx(changed).rejects();
}

// ---------------- refresh (C) ----------------

#[test]
fn refresh_accepts_same_script_plus_fee() {
    refresh("@SIG3").tx(refresh_tx()).accepts();
}

#[test]
fn refresh_does_not_bind_asset_amount_or_fee() {
    let tx = Tx {
        outputs: vec![
            Output { script: vec![0x51], asset: [7; 32], amount: 1, ..Default::default() },
            Output { script: vec![], asset: [8; 32], amount: 99_999, ..Default::default() },
        ],
        ..Default::default()
    };
    refresh("@SIG3").tx(tx).accepts();
    // no sequence / version constraint either
    refresh("@SIG3").tx(Tx { version: 1, ..refresh_tx() }).accepts();
}

#[test]
fn refresh_rejects_wrong_output_count() {
    let one = Tx { outputs: vec![Output { script: vec![0x51], ..Default::default() }], ..Default::default() };
    refresh("@SIG3").tx(one).rejects();
    let three = Tx {
        outputs: vec![
            Output { script: vec![0x51], ..Default::default() },
            Output::fee(500),
            Output::fee(500),
        ],
        ..Default::default()
    };
    refresh("@SIG3").tx(three).rejects();
}

#[test]
fn refresh_rejects_changed_script() {
    let tx = Tx {
        outputs: vec![Output { script: vec![0x52], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    refresh("@SIG3").tx(tx).rejects();
    // swapped order: fee first, script second
    let swapped = Tx {
        outputs: vec![Output::fee(1_000), Output { script: vec![0x51], ..Default::default() }],
        ..Default::default()
    };
    refresh("@SIG3").tx(swapped).rejects();
}

#[test]
fn refresh_rejects_non_fee_output1() {
    let tx = Tx {
        outputs: vec![
            Output { script: vec![0x51], ..Default::default() },
            Output { script: vec![0x52], amount: 1_000, ..Default::default() },
        ],
        ..Default::default()
    };
    refresh("@SIG3").tx(tx).rejects();
    // two outputs keeping the script, none a fee
    let tx = Tx {
        outputs: vec![
            Output { script: vec![0x51], ..Default::default() },
            Output { script: vec![0x51], amount: 1_000, ..Default::default() },
        ],
        ..Default::default()
    };
    refresh("@SIG3").tx(tx).rejects();
}

#[test]
fn refresh_requires_key_c() {
    refresh("@SIG1").tx(refresh_tx()).rejects();
    refresh("@SIG2").tx(refresh_tx()).rejects();
    refresh("@INVALID").tx(refresh_tx()).rejects();
}

#[test]
fn refresh_signature_covers_outputs() {
    let changed = Tx {
        outputs: vec![Output { script: vec![0x51], amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    refresh("@SIG3").signed_tx(refresh_tx()).tx(changed).rejects();
}

// ---------------- branch separation ----------------

#[test]
fn keys_are_bound_to_their_branch() {
    // C's signature on the cold branch, B's on refresh, A's on cold
    cold("@SIG3").tx(refresh_tx()).rejects();
    cold("@SIG1").tx(delayed(INHERIT_DELAY)).rejects();
    // B's signature cannot use the inheritance branch even with the delay
    inherit("@SIG2").tx(delayed(INHERIT_DELAY)).rejects();
}
