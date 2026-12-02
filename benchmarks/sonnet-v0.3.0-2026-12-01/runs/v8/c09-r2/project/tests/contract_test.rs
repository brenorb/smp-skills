mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

fn base<'a>() -> Spend<'a> {
    Spend::new(simplex_contract::artifacts::contract::ContractProgram::SOURCE)
}

fn inherit_with(sig: &str) -> Spend<'static> {
    base().witness("ACTION", &format!("Left({sig})"))
}
fn cold_with(sig: &str) -> Spend<'static> {
    base().witness("ACTION", &format!("Right(Left({sig}))"))
}
fn refresh_with(sig: &str) -> Spend<'static> {
    base().witness("ACTION", &format!("Right(Right({sig}))"))
}

fn inh_tx(version: u32, seq: u32) -> Tx {
    Tx { version, ..Tx::sequence(seq) }
}

#[test]
fn keys_match_spec() {
    assert_eq!(common::pubkey(1), "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
    let _ = SOURCE;
}

// ---------- inheritance (A = secret 1) ----------
#[test]
fn inherit_accepts_at_boundary() {
    inherit_with("@SIG1").tx(inh_tx(2, 25920)).accepts();
    inherit_with("@SIG1").tx(inh_tx(2, 25921)).accepts();
    inherit_with("@SIG1").tx(inh_tx(2, 0xffff)).accepts();
    inherit_with("@SIG1").tx(inh_tx(3, 25920)).accepts();
    // other bits (not 31/22) are unrestricted
    inherit_with("@SIG1").tx(inh_tx(2, 0x00010000 | 25920)).accepts();
    inherit_with("@SIG1").tx(inh_tx(2, 0x00200000 | 25920)).accepts();
    inherit_with("@SIG1").tx(inh_tx(2, 0x00800000 | 25920)).accepts();
}

#[test]
fn inherit_rejects_requirements() {
    inherit_with("@SIG1").tx(inh_tx(2, 25919)).rejects();
    inherit_with("@SIG1").tx(inh_tx(2, 0)).rejects();
    inherit_with("@SIG1").tx(inh_tx(1, 25920)).rejects();
    inherit_with("@SIG1").tx(inh_tx(0, 25920)).rejects();
    inherit_with("@SIG1").tx(inh_tx(2, 0x80000000 | 25920)).rejects();
    inherit_with("@SIG1").tx(inh_tx(2, 0x00400000 | 25920)).rejects();
    inherit_with("@SIG1").tx(inh_tx(2, 0xffffffff)).rejects();
    // default sequence 0xfffffffe has bit31 set
    inherit_with("@SIG1").rejects();
}

#[test]
fn inherit_bad_signatures() {
    inherit_with("@SIG2").tx(inh_tx(2, 25920)).rejects();
    inherit_with("@SIG3").tx(inh_tx(2, 25920)).rejects();
    inherit_with("@INVALID").tx(inh_tx(2, 25920)).rejects();
}

#[test]
fn inherit_signature_covers_tx() {
    inherit_with("@SIG1")
        .signed_tx(inh_tx(2, 25920))
        .tx(Tx { locktime: 7, ..inh_tx(2, 25920) })
        .rejects();
}

#[test]
fn inherit_uses_current_input_not_aggregate() {
    let good = Input { sequence: 25920, ..Default::default() };
    let bad = Input { sequence: 100, txid: [9; 32], ..Default::default() };
    // current input 0 bad, other input good: reject
    inherit_with("@SIG1")
        .tx(Tx { inputs: vec![bad.clone(), good.clone()], index: 0, ..Default::default() })
        .rejects();
    // current input 1 good, other input bad: accept
    inherit_with("@SIG1")
        .tx(Tx { inputs: vec![bad, good], index: 1, ..Default::default() })
        .accepts();
}

// ---------- cold (B = secret 2) ----------
#[test]
fn cold_accepts_unconstrained() {
    cold_with("@SIG2").accepts();
    cold_with("@SIG2").tx(inh_tx(1, 0)).accepts();
    cold_with("@SIG2").tx(Tx { locktime: 123, ..Tx::sequence(0) }).accepts();
    cold_with("@SIG2")
        .tx(Tx { outputs: vec![Output::fee(100_000)], ..Default::default() })
        .accepts();
}

#[test]
fn cold_rejects_wrong_sigs() {
    cold_with("@SIG1").rejects();
    cold_with("@SIG3").rejects();
    cold_with("@INVALID").rejects();
    cold_with("@SIG2").signed_tx(Tx::default()).tx(Tx { locktime: 9, ..Tx::sequence(0) }).rejects();
}

// ---------- refresh (C = secret 3) ----------
fn refresh_tx(out0_script: Vec<u8>, second: Output) -> Tx {
    Tx {
        outputs: vec![Output { script: out0_script, ..Default::default() }, second],
        ..Default::default()
    }
}

#[test]
fn refresh_accepts() {
    // input script default is [0x51]
    refresh_with("@SIG3").tx(refresh_tx(vec![0x51], Output::fee(1_000))).accepts();
    // amount/asset of output0 and fee amount/asset are unconstrained
    let t = Tx {
        outputs: vec![
            Output { script: vec![0x51], asset: [7; 32], amount: 5 },
            Output { asset: [8; 32], ..Output::fee(77) },
        ],
        ..Default::default()
    };
    refresh_with("@SIG3").tx(t).accepts();
    // version / sequence irrelevant
    let t = Tx { version: 1, ..refresh_tx(vec![0x51], Output::fee(1)) };
    refresh_with("@SIG3").tx(t).accepts();
}

#[test]
fn refresh_rejects_requirements() {
    // changed script
    refresh_with("@SIG3").tx(refresh_tx(vec![0x52], Output::fee(1_000))).rejects();
    // second output not a fee (has script)
    refresh_with("@SIG3")
        .tx(refresh_tx(vec![0x51], Output { script: vec![0x52], ..Default::default() }))
        .rejects();
    // one output
    refresh_with("@SIG3")
        .tx(Tx { outputs: vec![Output { script: vec![0x51], ..Default::default() }], ..Default::default() })
        .rejects();
    // fee first, script output second
    refresh_with("@SIG3")
        .tx(Tx { outputs: vec![Output::fee(1_000), Output { script: vec![0x51], ..Default::default() }], ..Default::default() })
        .rejects();
    // three outputs
    refresh_with("@SIG3")
        .tx(Tx {
            outputs: vec![
                Output { script: vec![0x51], ..Default::default() },
                Output { script: vec![0x51], ..Default::default() },
                Output::fee(1_000),
            ],
            ..Default::default()
        })
        .rejects();
    // no outputs
    refresh_with("@SIG3").tx(Tx { outputs: vec![], ..Default::default() }).rejects();
}

#[test]
fn refresh_rejects_bad_sigs() {
    let t = refresh_tx(vec![0x51], Output::fee(1_000));
    refresh_with("@SIG1").tx(t.clone()).rejects();
    refresh_with("@SIG2").tx(t.clone()).rejects();
    refresh_with("@INVALID").tx(t.clone()).rejects();
    refresh_with("@SIG3")
        .signed_tx(t.clone())
        .tx(refresh_tx(vec![0x51], Output::fee(999)))
        .rejects();
}

#[test]
fn refresh_script_is_current_input_script() {
    // current input index 1 has script 0x53; output0 must match that one
    let i0 = Input::default();
    let i1 = Input { script: vec![0x53], txid: [9; 32], ..Default::default() };
    let mk = |s: u8| Tx {
        inputs: vec![i0.clone(), i1.clone()],
        index: 1,
        outputs: vec![Output { script: vec![s], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    refresh_with("@SIG3").tx(mk(0x53)).accepts();
    refresh_with("@SIG3").tx(mk(0x51)).rejects();
}

// ---------- signatures are role-bound ----------
#[test]
fn wrong_role_signatures_rejected() {
    inherit_with("@SIG2").tx(inh_tx(2, 25920)).rejects();
    cold_with("@SIG3").rejects();
    refresh_with("@SIG2").tx(refresh_tx(vec![0x51], Output::fee(1_000))).rejects();
}
