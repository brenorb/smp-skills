mod common;
use common::{Input, Output, Spend, Tx, pubkey};

const RAW: &str = include_str!("../simf/contract.simf");
const A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const C: &str = "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9";

// Test keys: A is test key 1 (generator). B and C are replaced by test keys 2, 3.
fn source() -> &'static str {
    assert!(RAW.contains(&A[2..]) && RAW.contains(&B[2..]) && RAW.contains(&C[2..]));
    assert_eq!(pubkey(1), A);
    Box::leak(RAW.replace(&B[2..], &pubkey(2)[2..]).replace(&C[2..], &pubkey(3)[2..]).into_boxed_str())
}

fn inherit<'a>() -> Spend<'a> {
    Spend::new(source()).witness("ACTION", "Left(@SIG1)").tx(tx_inherit(25920, 2))
}
fn cold<'a>() -> Spend<'a> {
    Spend::new(source()).witness("ACTION", "Right(Left(@SIG2))")
}
fn refresh<'a>() -> Spend<'a> {
    Spend::new(source()).witness("ACTION", "Right(Right(@SIG3))").tx(refresh_tx(0x51, 2))
}

fn tx_inherit(sequence: u32, version: u32) -> Tx {
    Tx { version, ..Tx::sequence(sequence) }
}

fn refresh_tx(script0: u8, fee_outputs: usize) -> Tx {
    let mut outputs = vec![Output { script: vec![script0], ..Default::default() }];
    for _ in 0..fee_outputs.saturating_sub(1) {
        outputs.push(Output::fee(1000));
    }
    Tx { outputs, ..Default::default() }
}

#[test]
fn keys_match_samples() {
    assert_eq!(pubkey(1), A);
}

// ---- inheritance ----
#[test]
fn inheritance_boundary_accepts() {
    inherit().accepts();
    inherit().tx(tx_inherit(25921, 2)).accepts();
    inherit().tx(tx_inherit(0xffff, 3)).accepts();
    // bits outside the checked ones (e.g. bit 21, bit 30) are ignored
    inherit().tx(tx_inherit(0x0020_0000 | 25920, 2)).accepts();
    inherit().tx(tx_inherit(0x4000_0000 | 25920, 2)).accepts();
}

#[test]
fn inheritance_rejects() {
    inherit().tx(tx_inherit(25919, 2)).rejects(); // below low16
    inherit().tx(tx_inherit(0, 2)).rejects();
    inherit().tx(tx_inherit(25920, 1)).rejects(); // version
    inherit().tx(tx_inherit(25920, 0)).rejects();
    inherit().tx(tx_inherit(0x8000_0000 | 25920, 2)).rejects(); // disabled bit31
    inherit().tx(tx_inherit(0x0040_0000 | 25920, 2)).rejects(); // time bit22
    inherit().tx(tx_inherit(0xffff_ffff, 2)).rejects();
}

#[test]
fn inheritance_signature_required() {
    inherit().witness("ACTION", "Left(@SIG2)").rejects();
    inherit().witness("ACTION", "Left(@SIG3)").rejects();
    inherit().witness("ACTION", "Left(@INVALID)").rejects();
}

#[test]
fn inheritance_uses_current_input_not_aggregate() {
    // Input 0 (executing) has a too-small sequence; input 1 has a big one.
    let other = Input { sequence: 30000, ..Default::default() };
    let tx = Tx {
        version: 2,
        inputs: vec![Input { sequence: 100, ..Default::default() }, other.clone()],
        ..Default::default()
    };
    inherit().tx(tx).rejects();
    // Executing index 1 satisfies; input 0 small is irrelevant.
    let tx = Tx {
        version: 2,
        index: 1,
        inputs: vec![Input { sequence: 100, ..Default::default() }, other],
        ..Default::default()
    };
    inherit().tx(tx).accepts();
    // Current input fine, another input disabled/time-based: still accepted.
    let tx = Tx {
        version: 2,
        inputs: vec![
            Input { sequence: 25920, ..Default::default() },
            Input { sequence: 0xffff_ffff, ..Default::default() },
        ],
        ..Default::default()
    };
    inherit().tx(tx).accepts();
}

#[test]
fn inheritance_signature_covers_sequence() {
    inherit().signed_tx(tx_inherit(25920, 2)).tx(tx_inherit(30000, 2)).rejects();
}

// ---- cold ----
#[test]
fn cold_accepts_unrestricted() {
    cold().accepts();
    cold().tx(Tx::sequence(0)).accepts();
    cold().tx(Tx::sequence(0xffff_ffff)).accepts();
    cold().tx(Tx { version: 1, ..Default::default() }).accepts();
    cold().tx(Tx { outputs: vec![Output::fee(100_000)], ..Default::default() }).accepts();
    cold().tx(Tx { outputs: vec![], ..Default::default() }).accepts();
    cold().tx(Tx::locktime(5)).accepts();
}

#[test]
fn cold_signature_required() {
    cold().witness("ACTION", "Right(Left(@SIG1))").rejects();
    cold().witness("ACTION", "Right(Left(@SIG3))").rejects();
    cold().witness("ACTION", "Right(Left(@INVALID))").rejects();
}

#[test]
fn cold_signature_covers_outputs() {
    let changed = Tx { outputs: vec![Output::fee(100_000)], ..Default::default() };
    cold().signed_tx(Tx::default()).tx(changed).rejects();
}

// ---- refresh ----
#[test]
fn refresh_accepts() {
    refresh().accepts();
    // output0 amount/asset not preserved, arbitrary fee amount
    let tx = Tx {
        outputs: vec![
            Output { script: vec![0x51], amount: 5, asset: [7; 32] },
            Output::fee(99_995),
        ],
        ..Default::default()
    };
    refresh().tx(tx).accepts();
    // fee in a different asset; version 1; extra input
    let tx = Tx {
        version: 1,
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        outputs: vec![
            Output { script: vec![0x51], ..Default::default() },
            Output { asset: [3; 32], ..Output::fee(1) },
        ],
        ..Default::default()
    };
    refresh().tx(tx).accepts();
}

#[test]
fn refresh_rejects() {
    refresh().tx(refresh_tx(0x52, 2)).rejects(); // changed script
    refresh().tx(refresh_tx(0x51, 1)).rejects(); // one output
    // three outputs
    let three = Tx {
        outputs: vec![
            Output { script: vec![0x51], ..Default::default() },
            Output::fee(500),
            Output::fee(500),
        ],
        ..Default::default()
    };
    refresh().tx(three).rejects();
    // output1 not fee (non-empty script)
    let nonfee = Tx {
        outputs: vec![
            Output { script: vec![0x51], ..Default::default() },
            Output { script: vec![0x52], amount: 1000, ..Default::default() },
        ],
        ..Default::default()
    };
    refresh().tx(nonfee).rejects();
    // fee output first, script output second
    let swapped = Tx {
        outputs: vec![Output::fee(1000), Output { script: vec![0x51], ..Default::default() }],
        ..Default::default()
    };
    refresh().tx(swapped).rejects();
    refresh().tx(Tx { outputs: vec![], ..Default::default() }).rejects();
}

#[test]
fn refresh_signature_required() {
    refresh().witness("ACTION", "Right(Right(@SIG1))").rejects();
    refresh().witness("ACTION", "Right(Right(@SIG2))").rejects();
    refresh().witness("ACTION", "Right(Right(@INVALID))").rejects();
}

#[test]
fn refresh_signature_covers_outputs() {
    refresh()
        .signed_tx(refresh_tx(0x51, 2))
        .tx(Tx {
            outputs: vec![Output { script: vec![0x51], amount: 1, ..Default::default() }, Output::fee(1000)],
            ..Default::default()
        })
        .rejects();
}

#[test]
fn refresh_script_comes_from_current_input() {
    // executing input has script 0x53; output0 must match that one
    let mk = |s: u8| Tx {
        inputs: vec![Input { script: vec![0x53], ..Default::default() }],
        outputs: vec![Output { script: vec![s], ..Default::default() }, Output::fee(1000)],
        ..Default::default()
    };
    refresh().tx(mk(0x53)).accepts();
    refresh().tx(mk(0x51)).rejects();
}
