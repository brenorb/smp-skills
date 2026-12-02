mod common;
use common::{Input, Output, Spend, Tx, pubkey};

const SOURCE: &str = include_str!("../simf/contract.simf");
const A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const B: &str = "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const C: &str = "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9";

// Test keys: secret 1 is A. B and C have no known test secret, so swap them for keys 2 and 3.
fn source() -> &'static str {
    use std::sync::OnceLock;
    static S: OnceLock<String> = OnceLock::new();
    S.get_or_init(|| {
        assert!(SOURCE.contains(A) && SOURCE.contains(B) && SOURCE.contains(C));
        assert_eq!(pubkey(1), A, "key 1 must be A");
        SOURCE.replace(B, &pubkey(2)).replace(C, &pubkey(3))
    })
}

const OK_SEQ: u32 = 25920;

fn inherit<'a>() -> Spend<'a> {
    Spend::new(source()).witness("ACTION", "Left(@SIG1)").tx(inh_tx(OK_SEQ))
}
fn inh_tx(seq: u32) -> Tx {
    Tx { version: 2, ..Tx::sequence(seq) }
}
fn cold<'a>() -> Spend<'a> {
    Spend::new(source()).witness("ACTION", "Right(Left(@SIG2))")
}
fn refresh_tx() -> Tx {
    Tx {
        outputs: vec![Output { script: vec![0x51], ..Default::default() }, Output::fee(1000)],
        ..Default::default()
    }
}
fn refresh<'a>() -> Spend<'a> {
    Spend::new(source()).witness("ACTION", "Right(Right(@SIG3))").tx(refresh_tx())
}

#[test]
fn key_literals_are_as_requested() {
    assert!(SOURCE.contains(A) && SOURCE.contains(B) && SOURCE.contains(C));
    assert!(SOURCE.contains("25920"));
}

// ---- inheritance ----
#[test]
fn inheritance_boundary_accepts() {
    inherit().accepts();
    inherit().tx(inh_tx(OK_SEQ + 1)).accepts();
    inherit().tx(inh_tx(0xFFFF)).accepts();
    // version above 2
    inherit().tx(Tx { version: 3, ..Tx::sequence(OK_SEQ) }).accepts();
    // other bits (e.g. bit30, bit 16) are unconstrained
    inherit().tx(inh_tx(0x4000_0000 | OK_SEQ)).accepts();
    inherit().tx(inh_tx(0x0001_0000 | OK_SEQ)).accepts();
    inherit().tx(inh_tx(0x0020_0000 | OK_SEQ)).accepts(); // bit21
    inherit().tx(inh_tx(0x0080_0000 | OK_SEQ)).accepts(); // bit23
}

#[test]
fn inheritance_rejects() {
    inherit().tx(inh_tx(OK_SEQ - 1)).rejects();
    inherit().tx(inh_tx(0)).rejects();
    inherit().tx(Tx { version: 1, ..Tx::sequence(OK_SEQ) }).rejects();
    inherit().tx(Tx { version: 0, ..Tx::sequence(OK_SEQ) }).rejects();
    inherit().tx(inh_tx(0x8000_0000 | OK_SEQ)).rejects(); // bit31 set
    inherit().tx(inh_tx(0x0040_0000 | OK_SEQ)).rejects(); // bit22 set
    inherit().tx(inh_tx(0xFFFF_FFFF)).rejects();
}

#[test]
fn inheritance_signature_checks() {
    inherit().witness("ACTION", "Left(@SIG2)").rejects();
    inherit().witness("ACTION", "Left(@SIG3)").rejects();
    inherit().witness("ACTION", "Left(@INVALID)").rejects();
    // signature over a custom digest rather than sig_all_hash
    inherit().witness("ACTION", "Left(@MSG1)").message(|_| [1u8; 32]).rejects();
}

#[test]
fn inheritance_uses_current_input_not_aggregate() {
    // Another input satisfies the delay but the executing input (index 0) does not.
    let other = Input { sequence: OK_SEQ, ..Default::default() };
    let tx = Tx {
        version: 2,
        inputs: vec![Input { sequence: 100, ..Default::default() }, other.clone()],
        ..Default::default()
    };
    inherit().signed_tx(tx.clone()).tx(tx).rejects();
    // Reverse: current input satisfies, the other one does not.
    let tx = Tx {
        version: 2,
        inputs: vec![Input { sequence: OK_SEQ, ..Default::default() }, Input { sequence: 1, ..Default::default() }],
        ..Default::default()
    };
    inherit().signed_tx(tx.clone()).tx(tx).accepts();
    // Executing second input
    let tx = Tx {
        version: 2,
        index: 1,
        inputs: vec![Input { sequence: 1, ..Default::default() }, Input { sequence: OK_SEQ, ..Default::default() }],
        ..Default::default()
    };
    inherit().signed_tx(tx.clone()).tx(tx).accepts();
}

#[test]
fn inheritance_signature_covers_tx() {
    let changed = Tx { outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)], ..inh_tx(OK_SEQ) };
    inherit().signed_tx(inh_tx(OK_SEQ)).tx(changed).rejects();
}

#[test]
fn inheritance_ignores_outputs_and_locktime() {
    inherit().tx(Tx { locktime: 7, outputs: vec![Output::fee(5)], ..inh_tx(OK_SEQ) }).accepts();
}

// ---- cold ----
#[test]
fn cold_accepts_unrestricted() {
    cold().accepts();
    cold().tx(Tx { version: 1, ..Tx::sequence(0xFFFF_FFFF) }).accepts();
    cold().tx(Tx { version: 0, locktime: 9, outputs: vec![Output::fee(1)], ..Tx::sequence(0) }).accepts();
    cold().tx(refresh_tx()).accepts();
}

#[test]
fn cold_rejects_wrong_signature() {
    cold().witness("ACTION", "Right(Left(@SIG1))").rejects();
    cold().witness("ACTION", "Right(Left(@SIG3))").rejects();
    cold().witness("ACTION", "Right(Left(@INVALID))").rejects();
    cold().signed_tx(Tx::default()).tx(Tx { locktime: 3, ..Default::default() }).rejects();
}

// ---- refresh ----
#[test]
fn refresh_accepts() {
    refresh().accepts();
    // output0 asset/amount not constrained; fee amount/asset not constrained
    let t = Tx {
        outputs: vec![
            Output { script: vec![0x51], amount: 1, asset: [7; 32] },
            Output { asset: [9; 32], ..Output::fee(123_456) },
        ],
        ..Default::default()
    };
    refresh().tx(t).accepts();
    // no sequence/version/locktime restriction
    refresh().tx(Tx { version: 1, locktime: 1, ..refresh_tx() }).accepts();
    // extra input is fine
    let t = Tx { inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }], ..refresh_tx() };
    refresh().tx(t).accepts();
}

#[test]
fn refresh_rejects_structure() {
    // output0 script differs
    refresh().tx(Tx::default()).rejects();
    // three outputs
    let t = Tx {
        outputs: vec![Output { script: vec![0x51], ..Default::default() }, Output { script: vec![0x51], ..Default::default() }, Output::fee(1000)],
        ..Default::default()
    };
    refresh().tx(t).rejects();
    // one output
    let t = Tx { outputs: vec![Output { script: vec![0x51], ..Default::default() }], ..Default::default() };
    refresh().tx(t).rejects();
    // output1 not a fee (non-empty script)
    let t = Tx {
        outputs: vec![Output { script: vec![0x51], ..Default::default() }, Output { script: vec![0x52], ..Default::default() }],
        ..Default::default()
    };
    refresh().tx(t).rejects();
    // fee first, script second
    let t = Tx { outputs: vec![Output::fee(1000), Output { script: vec![0x51], ..Default::default() }], ..Default::default() };
    refresh().tx(t).rejects();
}

#[test]
fn refresh_compares_current_input_script() {
    // executing input 1 has script 0x53; output0 must equal that, not input 0's script
    let ins = vec![Input::default(), Input { script: vec![0x53], ..Default::default() }];
    let good = Tx {
        index: 1,
        inputs: ins.clone(),
        outputs: vec![Output { script: vec![0x53], ..Default::default() }, Output::fee(1000)],
        ..Default::default()
    };
    refresh().signed_tx(good.clone()).tx(good).accepts();
    let bad = Tx { index: 1, inputs: ins, ..refresh_tx() };
    refresh().signed_tx(bad.clone()).tx(bad).rejects();
}

#[test]
fn refresh_rejects_wrong_signature() {
    refresh().witness("ACTION", "Right(Right(@SIG1))").rejects();
    refresh().witness("ACTION", "Right(Right(@SIG2))").rejects();
    refresh().witness("ACTION", "Right(Right(@INVALID))").rejects();
    refresh().signed_tx(refresh_tx()).tx(Tx { locktime: 3, ..refresh_tx() }).rejects();
}
