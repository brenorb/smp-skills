mod common;
use common::{Input, Output, Spend, Tx, pubkey};

const SOURCE: &str = include_str!("../simf/contract.simf");

fn inherit<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("ACTION", "Left(@SIG1)").tx(Tx::sequence(25920))
}
fn cold<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("ACTION", "Right(Left(@SIG2))")
}
fn refresh_tx() -> Tx {
    Tx {
        outputs: vec![Output { script: vec![0x51], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    }
}
fn refresh<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("ACTION", "Right(Right(@SIG3))").tx(refresh_tx())
}

#[test]
fn keys_match_samples() {
    assert_eq!(pubkey(1), "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
    assert_eq!(pubkey(2), "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5");
    assert_eq!(pubkey(3), "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9");
}

// ---- inheritance ----
#[test]
fn inherit_accepts_at_boundary_and_above() {
    inherit().accepts();
    inherit().tx(Tx::sequence(25921)).accepts();
    inherit().tx(Tx::sequence(0xffff)).accepts();
    // only low 16 bits matter; higher bits (not 22/31) are ignored
    inherit().tx(Tx::sequence(0x0001_0000 | 25920)).accepts();
    inherit().tx(Tx { version: 3, ..Tx::sequence(25920) }).accepts();
}
#[test]
fn inherit_rejects_short_delay() {
    inherit().tx(Tx::sequence(25919)).rejects();
    inherit().tx(Tx::sequence(0)).rejects();
    inherit().tx(Tx::sequence(0x0001_0000 | 25919)).rejects();
}
#[test]
fn inherit_rejects_bad_flags_and_version() {
    inherit().tx(Tx::sequence(0x0040_0000 | 25920)).rejects(); // time unit
    inherit().tx(Tx::sequence(0x8000_0000 | 25920)).rejects(); // disabled
    inherit().tx(Tx::sequence(0xffff_ffff)).rejects();
    inherit().tx(Tx { version: 1, ..Tx::sequence(25920) }).rejects();
}
#[test]
fn inherit_ignores_other_inputs() {
    // another input satisfying the delay does not help the current one
    let tx = Tx {
        inputs: vec![
            Input { sequence: 100, ..Default::default() },
            Input { sequence: 30000, txid: [9; 32], ..Default::default() },
        ],
        ..Default::default()
    };
    inherit().tx(tx).rejects();
    // a bad other input does not hurt a good current one
    let tx = Tx {
        inputs: vec![
            Input { sequence: 25920, ..Default::default() },
            Input { sequence: 0xffff_ffff, txid: [9; 32], ..Default::default() },
        ],
        ..Default::default()
    };
    inherit().tx(tx).accepts();
}
#[test]
fn inherit_requires_key_a_signature() {
    inherit().witness("ACTION", "Left(@SIG2)").rejects();
    inherit().witness("ACTION", "Left(@SIG3)").rejects();
    inherit().witness("ACTION", "Left(@INVALID)").rejects();
}
#[test]
fn inherit_signature_commits_to_tx() {
    let changed = Tx { locktime: 7, ..Tx::sequence(25920) };
    inherit().signed_tx(Tx::sequence(25920)).tx(changed).rejects();
}

// ---- cold ----
#[test]
fn cold_accepts_unconstrained() {
    cold().accepts();
    cold().tx(Tx { version: 1, ..Tx::sequence(0xffff_ffff) }).accepts();
    cold().tx(Tx::sequence(0x8000_0000)).accepts();
    cold().tx(Tx { locktime: 999, ..Default::default() }).accepts();
    let three = Tx {
        outputs: vec![Output::default(), Output::default(), Output::fee(10)],
        ..Default::default()
    };
    cold().tx(three).accepts();
}
#[test]
fn cold_requires_key_b_signature() {
    cold().witness("ACTION", "Right(Left(@SIG1))").rejects();
    cold().witness("ACTION", "Right(Left(@SIG3))").rejects();
    cold().witness("ACTION", "Right(Left(@INVALID))").rejects();
    cold().signed_tx(Tx::default()).tx(Tx { locktime: 7, ..Default::default() }).rejects();
}

// ---- refresh ----
#[test]
fn refresh_accepts() {
    refresh().accepts();
}
#[test]
fn refresh_accepts_unrestricted_fields() {
    // different amount, asset and fee amount/asset; no timelock, any version
    let tx = Tx {
        version: 1,
        outputs: vec![
            Output { script: vec![0x51], asset: [7; 32], amount: 5 },
            Output { asset: [8; 32], ..Output::fee(77_777) },
        ],
        ..Tx::sequence(0xffff_ffff)
    };
    refresh().tx(tx).accepts();
}
#[test]
fn refresh_rejects_wrong_output_count() {
    let one = Tx { outputs: vec![Output { script: vec![0x51], ..Default::default() }], ..Default::default() };
    refresh().tx(one).rejects();
    let three = Tx {
        outputs: vec![
            Output { script: vec![0x51], ..Default::default() },
            Output::fee(500),
            Output::fee(500),
        ],
        ..Default::default()
    };
    refresh().tx(three).rejects();
    refresh().tx(Tx { outputs: vec![], ..Default::default() }).rejects();
}
#[test]
fn refresh_rejects_changed_script() {
    let tx = Tx { outputs: vec![Output::default(), Output::fee(1_000)], ..Default::default() }; // 0x52
    refresh().tx(tx).rejects();
}
#[test]
fn refresh_rejects_non_fee_output1() {
    let tx = Tx {
        outputs: vec![
            Output { script: vec![0x51], ..Default::default() },
            Output { script: vec![0x51], ..Default::default() },
        ],
        ..Default::default()
    };
    refresh().tx(tx).rejects();
    // fee output in the wrong position
    let tx = Tx {
        outputs: vec![Output::fee(1_000), Output { script: vec![0x51], ..Default::default() }],
        ..Default::default()
    };
    refresh().tx(tx).rejects();
}
#[test]
fn refresh_requires_key_c_signature() {
    refresh().witness("ACTION", "Right(Right(@SIG1))").rejects();
    refresh().witness("ACTION", "Right(Right(@SIG2))").rejects();
    refresh().witness("ACTION", "Right(Right(@INVALID))").rejects();
    let other = Tx { locktime: 3, ..refresh_tx() };
    refresh().signed_tx(refresh_tx()).tx(other).rejects();
}
#[test]
fn refresh_script_compared_with_spent_script() {
    // spent script differs: output0 must follow the spent script, not a constant
    let tx = Tx {
        inputs: vec![Input { script: vec![0x52], ..Default::default() }],
        ..refresh_tx()
    };
    refresh().tx(tx).rejects();
    let tx = Tx {
        inputs: vec![Input { script: vec![0x52], ..Default::default() }],
        outputs: vec![Output::default(), Output::fee(1_000)],
        ..Default::default()
    };
    refresh().tx(tx).accepts();
}
