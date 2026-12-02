mod common;
use common::{Input, Output, Spend, Tx, pubkey};

const SOURCE: &str = include_str!("../simf/contract.simf");

const INHERIT: &str = "Left(@SIG1)";
const COLD: &str = "Right(Left(@SIG2))";
const REFRESH: &str = "Right(Right(@SIG3))";

fn spend<'a>(w: &str) -> Spend<'a> {
    Spend::new(SOURCE).witness("ACTION", w)
}

fn seq_tx(version: u32, sequence: u32) -> Tx {
    Tx { version, ..Tx::sequence(sequence) }
}

fn refresh_tx(outputs: Vec<Output>) -> Tx {
    Tx { outputs, ..Default::default() }
}

fn same_script() -> Output {
    // Default input script is [0x51].
    Output { script: vec![0x51], ..Default::default() }
}

#[test]
fn fixed_keys_match_sample_keys() {
    assert_eq!(pubkey(1), "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
    assert_eq!(pubkey(2), "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5");
    assert_eq!(pubkey(3), "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9");
}

// ---------- inheritance ----------

#[test]
fn inheritance_boundary_accepts() {
    spend(INHERIT).tx(seq_tx(2, 25920)).accepts();
    spend(INHERIT).tx(seq_tx(2, 25921)).accepts();
    spend(INHERIT).tx(seq_tx(2, 65535)).accepts();
    spend(INHERIT).tx(seq_tx(3, 25920)).accepts();
    // Bits outside bit31/bit22/low16 do not matter.
    spend(INHERIT).tx(seq_tx(2, 0x0001_0000 | 25920)).accepts();
    spend(INHERIT).tx(seq_tx(2, 0x0020_0000 | 25920)).accepts();
}

#[test]
fn inheritance_rejections() {
    spend(INHERIT).tx(seq_tx(2, 25919)).rejects();
    spend(INHERIT).tx(seq_tx(2, 0)).rejects();
    spend(INHERIT).tx(seq_tx(1, 25920)).rejects();
    spend(INHERIT).tx(seq_tx(0, 65535)).rejects();
    spend(INHERIT).tx(seq_tx(2, 0x8000_0000 | 25920)).rejects(); // bit31 set
    spend(INHERIT).tx(seq_tx(2, 0x0040_0000 | 25920)).rejects(); // bit22 set (time)
    spend(INHERIT).tx(seq_tx(2, 0xffff_ffff)).rejects();
}

#[test]
fn inheritance_uses_current_input_not_aggregate() {
    let other_ok = Tx {
        inputs: vec![
            Input { sequence: 100, ..Default::default() },
            Input { txid: [9; 32], sequence: 30000, ..Default::default() },
        ],
        ..Default::default()
    };
    spend(INHERIT).tx(other_ok.clone()).rejects();
    // Current index 1 satisfies, input 0 does not.
    let cur1 = Tx { index: 1, ..other_ok };
    spend(INHERIT).tx(cur1).accepts();
}

#[test]
fn inheritance_signature_requirements() {
    let ok = seq_tx(2, 25920);
    spend("Left(@SIG2)").tx(ok.clone()).rejects();
    spend("Left(@SIG3)").tx(ok.clone()).rejects();
    spend("Left(@INVALID)").tx(ok.clone()).rejects();
    let other = Tx { version: 2, inputs: vec![Input { sequence: 25920, txid: [4; 32], ..Default::default() }], ..Default::default() };
    spend(INHERIT).signed_tx(ok).tx(other).rejects();
}

// ---------- cold ----------

#[test]
fn cold_unrestricted() {
    spend(COLD).accepts();
    spend(COLD).tx(seq_tx(1, 0xffff_ffff)).accepts();
    spend(COLD).tx(seq_tx(0, 0)).accepts();
    spend(COLD).tx(Tx { locktime: 700_000_000, ..Default::default() }).accepts();
    spend(COLD).tx(refresh_tx(vec![Output::default()])).accepts();
    spend(COLD).tx(refresh_tx(vec![])).accepts();
}

#[test]
fn cold_signature_requirements() {
    spend("Right(Left(@SIG1))").rejects();
    spend("Right(Left(@SIG3))").rejects();
    spend("Right(Left(@INVALID))").rejects();
    let changed = refresh_tx(vec![Output { amount: 5, ..Default::default() }, Output::fee(1)]);
    spend(COLD).signed_tx(Tx::default()).tx(changed).rejects();
}

// ---------- refresh ----------

#[test]
fn refresh_accepts() {
    spend(REFRESH).tx(refresh_tx(vec![same_script(), Output::fee(1_000)])).accepts();
    // Amount/asset of output0 are not preserved; fee is uncapped; fee asset free; sequence/version free.
    spend(REFRESH)
        .tx(refresh_tx(vec![
            Output { script: vec![0x51], amount: 1, asset: [7; 32] },
            Output { asset: [8; 32], ..Output::fee(99_999) },
        ]))
        .accepts();
    spend(REFRESH)
        .tx(Tx { version: 1, inputs: vec![Input { sequence: 0, ..Default::default() }], outputs: vec![same_script(), Output::fee(1)], ..Default::default() })
        .accepts();
}

#[test]
fn refresh_rejects_bad_shape() {
    // one output
    spend(REFRESH).tx(refresh_tx(vec![same_script()])).rejects();
    spend(REFRESH).tx(refresh_tx(vec![Output::fee(1_000)])).rejects();
    // no outputs
    spend(REFRESH).tx(refresh_tx(vec![])).rejects();
    // three outputs
    spend(REFRESH).tx(refresh_tx(vec![same_script(), Output::fee(500), Output::fee(500)])).rejects();
    // output0 script differs
    spend(REFRESH).tx(refresh_tx(vec![Output::default(), Output::fee(1_000)])).rejects();
    // output1 not a fee (non-empty script)
    spend(REFRESH).tx(refresh_tx(vec![same_script(), same_script()])).rejects();
    // fee in position 0 and script copy in position 1
    spend(REFRESH).tx(refresh_tx(vec![Output::fee(1_000), same_script()])).rejects();
}

#[test]
fn refresh_signature_requirements() {
    let good = refresh_tx(vec![same_script(), Output::fee(1_000)]);
    spend("Right(Right(@SIG1))").tx(good.clone()).rejects();
    spend("Right(Right(@SIG2))").tx(good.clone()).rejects();
    spend("Right(Right(@INVALID))").tx(good.clone()).rejects();
    let altered = refresh_tx(vec![same_script(), Output::fee(2_000)]);
    spend(REFRESH).signed_tx(good).tx(altered).rejects();
}

#[test]
fn refresh_script_compared_with_current_input() {
    // With current index 1 whose script is [0x53], output0 must carry [0x53].
    let inputs = vec![
        Input::default(),
        Input { txid: [9; 32], script: vec![0x53], ..Default::default() },
    ];
    let ok = Tx {
        inputs: inputs.clone(),
        index: 1,
        outputs: vec![Output { script: vec![0x53], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    spend(REFRESH).tx(ok).accepts();
    let bad = Tx { inputs, index: 1, outputs: vec![same_script(), Output::fee(1_000)], ..Default::default() };
    spend(REFRESH).tx(bad).rejects();
}

// ---------- helpers directly ----------

#[test]
fn helper_delay_direct() {
    let src = "use crate::lib::checks::require_current_input_delay; fn main() { require_current_input_delay(25920) }";
    Spend::new(src).tx(seq_tx(2, 25920)).accepts();
    Spend::new(src).tx(seq_tx(2, 25919)).rejects();
    let src0 = "use crate::lib::checks::require_current_input_delay; fn main() { require_current_input_delay(0) }";
    Spend::new(src0).tx(seq_tx(2, 0)).accepts();
    Spend::new(src0).tx(seq_tx(1, 0)).rejects();
    Spend::new(src0).tx(seq_tx(2, 0x8000_0000)).rejects();
}

#[test]
fn helper_refresh_shape_direct() {
    let src = "use crate::lib::checks::require_refresh_shape; fn main() { require_refresh_shape() }";
    Spend::new(src).tx(refresh_tx(vec![same_script(), Output::fee(1)])).accepts();
    Spend::new(src).tx(refresh_tx(vec![same_script()])).rejects();
    Spend::new(src).tx(refresh_tx(vec![Output::default(), Output::fee(1)])).rejects();
}
