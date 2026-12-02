mod common;
use common::{Input, Output, Spend, Tx, pubkey};

const SOURCE: &str = include_str!("../simf/contract.simf");

const INH: &str = "Left(@SIG1)";
const COLD: &str = "Right(Left(@SIG2))";
const REF: &str = "Right(Right(@SIG3))";

fn path<'a>(w: &str) -> Spend<'a> {
    Spend::new(SOURCE).witness("PATH", w)
}

fn seq(n: u32) -> Tx {
    Tx::sequence(n)
}

#[test]
fn keys_are_the_requested_ones() {
    assert_eq!(pubkey(1), "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
    // B and C are not test secrets 1..8 in general; their literals are checked by the source.
    assert!(SOURCE.contains("c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5"));
    assert!(SOURCE.contains("f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9"));
}

// ---- inheritance ----
#[test]
fn inherit_boundary_accepts() {
    path(INH).tx(seq(25920)).accepts();
    path(INH).tx(seq(25921)).accepts();
    path(INH).tx(seq(0xffff)).accepts();
    // high bits other than 31/22 are ignored
    path(INH).tx(seq(0x0020_0000 | 25920)).accepts();
    path(INH).tx(Tx { version: 3, ..seq(25920) }).accepts();
}

#[test]
fn inherit_rejections() {
    path(INH).tx(seq(25919)).rejects();
    path(INH).tx(seq(0)).rejects();
    path(INH).tx(Tx { version: 1, ..seq(25920) }).rejects();
    path(INH).tx(Tx { version: 0, ..seq(25920) }).rejects();
    path(INH).tx(seq(0x8000_0000 | 25920)).rejects(); // bit31 set
    path(INH).tx(seq(0x0040_0000 | 25920)).rejects(); // bit22 set (time)
    // wrong key / invalid signature
    path("Left(@SIG2)").tx(seq(25920)).rejects();
    path("Left(@INVALID)").tx(seq(25920)).rejects();
}

#[test]
fn inherit_uses_current_input_not_aggregate() {
    // another input satisfies the delay, current input (index 0) does not
    let tx = Tx {
        inputs: vec![
            Input { sequence: 100, ..Default::default() },
            Input { txid: [9; 32], sequence: 30000, ..Default::default() },
        ],
        ..Default::default()
    };
    path(INH).tx(tx).rejects();
    // current input index 1 satisfies it, input 0 does not
    let tx = Tx {
        inputs: vec![
            Input { sequence: 100, ..Default::default() },
            Input { txid: [9; 32], sequence: 30000, ..Default::default() },
        ],
        index: 1,
        ..Default::default()
    };
    path(INH).tx(tx).accepts();
}

#[test]
fn inherit_signature_covers_tx() {
    let more = Tx {
        inputs: vec![Input { sequence: 25920, ..Default::default() }, Input { txid: [9; 32], ..Default::default() }],
        ..Default::default()
    };
    path(INH).signed_tx(seq(25920)).tx(more).rejects();
}

// ---- cold ----
#[test]
fn cold_accepts_anything() {
    path(COLD).accepts();
    path(COLD).tx(Tx { version: 1, ..seq(0xffff_ffff) }).accepts();
    path(COLD).tx(Tx { locktime: 7, ..seq(0) }).accepts();
    let three = Tx {
        outputs: vec![Output::default(), Output::default(), Output::fee(1_000)],
        ..Default::default()
    };
    path(COLD).tx(three).accepts();
}

#[test]
fn cold_rejections() {
    path("Right(Left(@SIG1))").rejects();
    path("Right(Left(@SIG3))").rejects();
    path("Right(Left(@INVALID))").rejects();
    let changed = Tx { outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)], ..Default::default() };
    path(COLD).signed_tx(Tx::default()).tx(changed).rejects();
}

// ---- refresh ----
fn refresh_tx(first: Output, second: Output) -> Tx {
    Tx { outputs: vec![first, second], ..Default::default() }
}
fn same_script() -> Output {
    Output { script: vec![0x51], ..Default::default() }
}

#[test]
fn refresh_accepts() {
    path(REF).tx(refresh_tx(same_script(), Output::fee(1_000))).accepts();
    // amount, asset and fee are not constrained
    path(REF).tx(refresh_tx(Output { amount: 5, ..same_script() }, Output::fee(77_777))).accepts();
    path(REF).tx(refresh_tx(Output { asset: [7; 32], ..same_script() }, Output::fee(1))).accepts();
    // no timelock or version constraint
    path(REF)
        .tx(Tx { version: 1, ..refresh_tx(same_script(), Output::fee(1_000)) })
        .accepts();
}

#[test]
fn refresh_rejections() {
    // different script (default output script is 0x52)
    path(REF).tx(refresh_tx(Output::default(), Output::fee(1_000))).rejects();
    // output1 not a fee
    path(REF).tx(refresh_tx(same_script(), Output { script: vec![0x51], ..Default::default() })).rejects();
    path(REF).tx(refresh_tx(same_script(), Output { script: vec![0x52], ..Default::default() })).rejects();
    // swapped order: fee first
    path(REF).tx(refresh_tx(Output::fee(1_000), same_script())).rejects();
    // one output
    path(REF).tx(Tx { outputs: vec![same_script()], ..Default::default() }).rejects();
    // three outputs
    path(REF)
        .tx(Tx { outputs: vec![same_script(), same_script(), Output::fee(1_000)], ..Default::default() })
        .rejects();
    path(REF)
        .tx(Tx { outputs: vec![same_script(), Output::fee(500), Output::fee(500)], ..Default::default() })
        .rejects();
    // wrong signatures
    let ok = refresh_tx(same_script(), Output::fee(1_000));
    path("Right(Right(@SIG1))").tx(ok.clone()).rejects();
    path("Right(Right(@SIG2))").tx(ok.clone()).rejects();
    path("Right(Right(@INVALID))").tx(ok.clone()).rejects();
    // signature covers outputs
    let other = refresh_tx(same_script(), Output::fee(2_000));
    path(REF).signed_tx(ok).tx(other).rejects();
}
