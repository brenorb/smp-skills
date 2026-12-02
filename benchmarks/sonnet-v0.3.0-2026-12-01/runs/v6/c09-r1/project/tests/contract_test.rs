mod common;
use common::{Input, Output, Spend, Tx, pubkey};

const SOURCE: &str = include_str!("../simf/contract.simf");

fn inherit<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("ACTION", "Left(@SIG1)")
}
fn cold<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("ACTION", "Right(Left(@SIG2))")
}
fn refresh<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("ACTION", "Right(Right(@SIG3))")
}

fn seq_tx(version: u32, sequence: u32) -> Tx {
    Tx { version, ..Tx::sequence(sequence) }
}

fn refresh_tx(outputs: Vec<Output>) -> Tx {
    Tx { outputs, ..Default::default() }
}
fn keep() -> Output {
    Output { script: vec![0x51], ..Default::default() }
}

#[test]
fn keys_match_samples() {
    assert_eq!(pubkey(1), "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
    assert_eq!(pubkey(2), "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5");
    assert_eq!(pubkey(3), "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9");
}

#[test]
fn inheritance_boundary() {
    inherit().tx(seq_tx(2, 25920)).accepts();
    inherit().tx(seq_tx(2, 25921)).accepts();
    inherit().tx(seq_tx(2, 0xffff)).accepts();
    inherit().tx(seq_tx(3, 25920)).accepts();
    inherit().tx(seq_tx(2, 25919)).rejects();
    inherit().tx(seq_tx(2, 0)).rejects();
}

#[test]
fn inheritance_sequence_bits() {
    // bit22 set (time based) rejects even with large low bits
    inherit().tx(seq_tx(2, (1 << 22) | 30000)).rejects();
    // bit31 set (disabled) rejects
    inherit().tx(seq_tx(2, 0x8000_0000 | 30000)).rejects();
    inherit().tx(seq_tx(2, 0xffff_ffff)).rejects();
    // other bits (16..21) are ignored
    inherit().tx(seq_tx(2, (1 << 16) | 25920)).accepts();
    inherit().tx(seq_tx(2, (1 << 16) | 25919)).rejects();
}

#[test]
fn inheritance_version() {
    inherit().tx(seq_tx(1, 30000)).rejects();
    inherit().tx(seq_tx(0, 30000)).rejects();
}

#[test]
fn inheritance_uses_current_input_not_aggregate() {
    // input 0 is current and has a short delay; input 1 has a long one
    let tx = Tx {
        inputs: vec![
            Input { sequence: 10, ..Default::default() },
            Input { txid: [9; 32], sequence: 30000, ..Default::default() },
        ],
        ..Default::default()
    };
    inherit().tx(tx.clone()).rejects();
    // current is index 1 with the long delay: accepts
    inherit().tx(Tx { index: 1, ..tx }).accepts();
    // current is long, other short: still accepts
    let tx2 = Tx {
        inputs: vec![
            Input { sequence: 30000, ..Default::default() },
            Input { txid: [9; 32], sequence: 10, ..Default::default() },
        ],
        ..Default::default()
    };
    inherit().tx(tx2).accepts();
}

#[test]
fn inheritance_requires_key_a_signature() {
    let tx = seq_tx(2, 25920);
    inherit().tx(tx.clone()).witness("ACTION", "Left(@SIG2)").rejects();
    inherit().tx(tx.clone()).witness("ACTION", "Left(@SIG3)").rejects();
    inherit().tx(tx.clone()).witness("ACTION", "Left(@INVALID)").rejects();
    // signature must commit to this tx
    inherit().signed_tx(seq_tx(2, 25921)).tx(tx).rejects();
}

#[test]
fn cold_unrestricted() {
    cold().accepts();
    cold().tx(seq_tx(1, 0xffff_ffff)).accepts();
    cold().tx(Tx { locktime: 7, ..Default::default() }).accepts();
    cold()
        .tx(Tx { outputs: vec![Output { amount: 5, script: vec![0x77], ..Default::default() }], ..Default::default() })
        .accepts();
    cold().tx(Tx { outputs: vec![], ..Default::default() }).accepts();
}

#[test]
fn cold_requires_key_b_signature() {
    cold().witness("ACTION", "Right(Left(@SIG1))").rejects();
    cold().witness("ACTION", "Right(Left(@SIG3))").rejects();
    cold().witness("ACTION", "Right(Left(@INVALID))").rejects();
    cold().signed_tx(Tx::default()).tx(Tx { locktime: 9, ..Default::default() }).rejects();
}

#[test]
fn refresh_accepts_valid_shape() {
    refresh().tx(refresh_tx(vec![keep(), Output::fee(1_000)])).accepts();
    // amount, asset and fee amount/asset unrestricted
    refresh()
        .tx(refresh_tx(vec![
            Output { asset: [7; 32], amount: 1, script: vec![0x51] },
            Output { asset: [8; 32], ..Output::fee(123_456) },
        ]))
        .accepts();
    refresh().tx(refresh_tx(vec![Output { amount: 200_000, script: vec![0x51], ..Default::default() }, Output::fee(0)])).accepts();
    // low-sequence / version / locktime irrelevant
    refresh()
        .tx(Tx { version: 1, locktime: 3, ..refresh_tx(vec![keep(), Output::fee(1_000)]) })
        .accepts();
}

#[test]
fn refresh_rejects_bad_shape() {
    // changed script
    refresh().tx(refresh_tx(vec![Output::default(), Output::fee(1_000)])).rejects();
    // output1 not a fee
    refresh().tx(refresh_tx(vec![keep(), Output { script: vec![0x51], ..Default::default() }])).rejects();
    // fee first, wrong order
    refresh().tx(refresh_tx(vec![Output::fee(1_000), keep()])).rejects();
    // three outputs
    refresh().tx(refresh_tx(vec![keep(), Output::fee(500), Output::fee(500)])).rejects();
    refresh().tx(refresh_tx(vec![keep(), Output::fee(500), keep()])).rejects();
    // one output / none
    refresh().tx(refresh_tx(vec![keep()])).rejects();
    refresh().tx(refresh_tx(vec![])).rejects();
}

#[test]
fn refresh_uses_current_input_script() {
    // current is input 1 with script 0x53; output0 must match 0x53, not input 0's 0x51
    let inputs = vec![
        Input::default(),
        Input { txid: [9; 32], script: vec![0x53], ..Default::default() },
    ];
    let mk = |s: u8| Tx {
        inputs: inputs.clone(),
        index: 1,
        outputs: vec![Output { script: vec![s], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    refresh().tx(mk(0x53)).accepts();
    refresh().tx(mk(0x51)).rejects();
}

#[test]
fn refresh_requires_key_c_signature() {
    let tx = refresh_tx(vec![keep(), Output::fee(1_000)]);
    refresh().tx(tx.clone()).witness("ACTION", "Right(Right(@SIG1))").rejects();
    refresh().tx(tx.clone()).witness("ACTION", "Right(Right(@SIG2))").rejects();
    refresh().tx(tx.clone()).witness("ACTION", "Right(Right(@INVALID))").rejects();
    refresh().signed_tx(Tx::default()).tx(tx).rejects();
}

#[test]
fn helper_require_own_block_delay_edges() {
    let src = "use crate::lib::policy::require_own_block_delay; fn main() { require_own_block_delay(25920); }";
    Spend::new(src).tx(seq_tx(2, 25920)).accepts();
    Spend::new(src).tx(seq_tx(2, 25919)).rejects();
    Spend::new(src).tx(seq_tx(1, 25920)).rejects();
}

#[test]
fn helper_require_refresh_shape_edges() {
    let src = "use crate::lib::policy::require_refresh_shape; fn main() { require_refresh_shape(); }";
    Spend::new(src).tx(refresh_tx(vec![keep(), Output::fee(1)])).accepts();
    Spend::new(src).tx(refresh_tx(vec![keep(), Output::fee(1), Output::fee(1)])).rejects();
}

#[test]
fn helper_check_sig() {
    let src = "use crate::lib::auth::check_sig; fn main() { check_sig(0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798, witness::S); }";
    Spend::new(src).witness("S", "@SIG1").accepts();
    Spend::new(src).witness("S", "@SIG2").rejects();
}
