mod common;
mod kit;

use common::{Spend, Tx};
use kit::*;
use std::sync::OnceLock;

const SOURCE: &str = include_str!("../simf/contract.simf");

const ACCEPT: &str = "Left(Left(()))";
const CANCEL: &str = "Left(Right(()))";
fn partial(d: u64, x: u64) -> String {
    format!("Right(Left(Left(({d}, {x}))))")
}
fn full(d: u64) -> String {
    format!("Right(Left(Right({d})))")
}
fn liquidate(d: u64) -> String {
    format!("Right(Right({d}))")
}

fn cmr_bytes() -> &'static Vec<u8> {
    static CMR: OnceLock<Vec<u8>> = OnceLock::new();
    CMR.get_or_init(|| cmr(SOURCE))
}
fn s(active: bool, d: u64) -> Vec<u8> {
    state(cmr_bytes(), active, d)
}
fn spend(sel: &str, tx: Tx) -> Spend<'static> {
    with_params(Spend::new(SOURCE)).witness("SELECTOR", sel).tx(tx)
}
fn t(index: usize, inputs: Vec<common::Input>, outputs: Vec<common::Output>) -> Tx {
    Tx { index, inputs, outputs, ..Default::default() }
}
fn any() -> Vec<u8> {
    vec![0x51]
}

// ---------- scenarios (C=1000, P=1000, R=1000bps: I=100, T=1100, Q(I)=10) ----------

fn accept_tx() -> Tx {
    t(
        0,
        vec![inp(CA, C, s(false, 1100)), inp(LN, 1, any())],
        vec![out(CA, C, s(true, 1100)), out(PA, P, plain(PH)), out(LN, 1, any())],
    )
}
fn cancel_tx() -> Tx {
    t(
        0,
        vec![inp(CA, C, s(false, 1100)), inp(LN, 1, any()), inp(BN, 1, any())],
        vec![burn(LN, 1), burn(BN, 1)],
    )
}
// paid == 0, x = 550: fee_this=100, protocol_this=10 (FF), lender_this=540 (LA)
fn partial1_tx() -> Tx {
    t(
        1,
        vec![inp(BN, 1, any()), inp(CA, 1000, s(true, 1100))],
        vec![out(BN, 1, any()), out(CA, 500, s(true, 550)), out(PA, 540, plain(LA)), out(PA, 10, plain(FF))],
    )
}
// d=550, x=275: protocol vault finalized, so no protocol checks
fn partial2_tx() -> Tx {
    t(
        1,
        vec![inp(BN, 1, any()), inp(CA, 500, s(true, 550)), inp(PA, 540, plain(LA))],
        vec![out(BN, 1, any()), out(CA, 250, s(true, 275)), out(PA, 815, plain(LA))],
    )
}
// d=1100, x=50: protocol_this=5 -> FA
fn partial3_tx() -> Tx {
    t(
        1,
        vec![inp(BN, 1, any()), inp(CA, 1000, s(true, 1100))],
        vec![out(BN, 1, any()), out(CA, 955, s(true, 1050)), out(PA, 45, plain(LA)), out(PA, 5, plain(FA))],
    )
}
// d=1050, x=100: protocol_paid=5<10 -> FA input, FF output
fn partial4_tx() -> Tx {
    t(
        1,
        vec![inp(BN, 1, any()), inp(CA, 955, s(true, 1050)), inp(PA, 45, plain(LA)), inp(PA, 5, plain(FA))],
        vec![out(BN, 1, any()), out(CA, 865, s(true, 950)), out(PA, 140, plain(LA)), out(PA, 10, plain(FF))],
    )
}
fn full1_tx() -> Tx {
    t(
        1,
        vec![inp(BN, 1, any()), inp(CA, 1000, s(true, 1100))],
        vec![burn(BN, 1), out(PA, 1090, plain(LF)), out(PA, 10, plain(FF))],
    )
}
fn full2_tx() -> Tx {
    t(
        1,
        vec![inp(BN, 1, any()), inp(CA, 500, s(true, 550)), inp(PA, 540, plain(LA))],
        vec![burn(BN, 1), out(PA, 1090, plain(LF))],
    )
}
fn full3_tx() -> Tx {
    t(
        1,
        vec![inp(BN, 1, any()), inp(CA, 955, s(true, 1050)), inp(PA, 45, plain(LA)), inp(PA, 5, plain(FA))],
        vec![burn(BN, 1), out(PA, 1090, plain(LF)), out(PA, 10, plain(FF))],
    )
}
fn liq_tx() -> Tx {
    Tx { locktime: E, ..t(0, vec![inp(CA, 1000, s(true, 1100)), inp(LN, 1, any())], vec![burn(LN, 1)]) }
}

fn mutated(base: Tx, f: impl Fn(&mut Tx)) -> Tx {
    let mut tx = base;
    f(&mut tx);
    tx
}

// ---------- acceptance ----------

#[test]
fn accept_path() {
    spend(ACCEPT, accept_tx()).accepts();
    // unconstrained: scripts of LN input/output, extra outputs, expiry irrelevant
    let tx = mutated(accept_tx(), |tx| {
        tx.inputs[1].script = plain(99);
        tx.outputs[2].script = plain(98);
        tx.outputs.push(common::Output::fee(5));
        tx.locktime = 0;
    });
    spend(ACCEPT, tx).accepts();
}

#[test]
fn accept_rejections() {
    let bad: Vec<Box<dyn Fn(&mut Tx)>> = vec![
        Box::new(|tx| tx.index = 1),
        Box::new(|tx| tx.inputs[0].script = s(true, 1100)),
        Box::new(|tx| tx.inputs[0].script = s(false, 1099)),
        Box::new(|tx| tx.inputs[0].amount = C - 1),
        Box::new(|tx| tx.inputs[0].asset = id(9)),
        Box::new(|tx| tx.outputs[0].script = s(false, 1100)),
        Box::new(|tx| tx.outputs[0].script = s(true, 1000)),
        Box::new(|tx| tx.outputs[0].amount = C - 1),
        Box::new(|tx| tx.outputs[0].asset = id(9)),
        Box::new(|tx| tx.inputs[1].asset = id(9)),
        Box::new(|tx| tx.inputs[1].amount = 2),
        Box::new(|tx| tx.outputs[2].asset = id(9)),
        Box::new(|tx| tx.outputs[2].amount = 2),
        Box::new(|tx| tx.outputs[1].amount = P - 1),
        Box::new(|tx| tx.outputs[1].asset = id(9)),
        Box::new(|tx| tx.outputs[1].script = plain(77)),
        Box::new(|tx| { tx.outputs.truncate(2); }),
        Box::new(|tx| { tx.inputs.truncate(1); }),
    ];
    for (i, f) in bad.iter().enumerate() {
        let tx = mutated(accept_tx(), |x| f(x));
        let r = spend(ACCEPT, tx).run();
        assert!(matches!(&r, Err(e) if e.stage == "execution"), "accept case {i}: {r:?}");
    }
}

// ---------- cancellation ----------

#[test]
fn cancel_path() {
    spend(CANCEL, cancel_tx()).accepts();
    // no deadline / destination / signature
    let tx = mutated(cancel_tx(), |tx| {
        tx.locktime = 5_000;
        tx.outputs.push(common::Output::fee(5));
        tx.inputs[1].script = plain(50);
    });
    spend(CANCEL, tx).accepts();
}

#[test]
fn cancel_rejections() {
    let bad: Vec<Box<dyn Fn(&mut Tx)>> = vec![
        Box::new(|tx| tx.index = 1),
        Box::new(|tx| tx.inputs[0].script = s(true, 1100)),
        Box::new(|tx| tx.inputs[0].amount = C + 1),
        Box::new(|tx| tx.inputs[1].asset = id(9)),
        Box::new(|tx| tx.inputs[1].amount = 2),
        Box::new(|tx| tx.inputs[2].asset = id(9)),
        Box::new(|tx| tx.outputs[0].script = any()),             // not a null datum
        Box::new(|tx| tx.outputs[1].script = any()),
        Box::new(|tx| tx.outputs[0].asset = id(9)),
        Box::new(|tx| tx.outputs[1].asset = id(9)),
        Box::new(|tx| tx.outputs[0].amount = 2),
        Box::new(|tx| tx.outputs[1].amount = 0),
        Box::new(|tx| { tx.outputs.truncate(1); }),
        Box::new(|tx| tx.outputs.swap(0, 1)),
    ];
    for (i, f) in bad.iter().enumerate() {
        let tx = mutated(cancel_tx(), |x| f(x));
        let r = spend(CANCEL, tx).run();
        assert!(matches!(&r, Err(e) if e.stage == "execution"), "cancel case {i}: {r:?}");
    }
}

// ---------- partial repayment ----------

#[test]
fn partial_paths() {
    spend(&partial(1100, 550), partial1_tx()).accepts();
    spend(&partial(550, 275), partial2_tx()).accepts();
    spend(&partial(1100, 50), partial3_tx()).accepts();
    spend(&partial(1050, 100), partial4_tx()).accepts();
    // no time condition, unrestricted NFT scripts, no collateral payout required
    let tx = mutated(partial1_tx(), |tx| {
        tx.locktime = 600_000_000;
        tx.inputs[0].script = plain(60);
        tx.outputs[0].script = plain(61);
    });
    spend(&partial(1100, 550), tx).accepts();
}

#[test]
fn partial_rejections() {
    let sel = partial(1100, 550);
    let bad: Vec<Box<dyn Fn(&mut Tx)>> = vec![
        Box::new(|tx| tx.index = 0),
        Box::new(|tx| tx.inputs[1].script = s(true, 1000)),
        Box::new(|tx| tx.inputs[1].script = s(false, 1100)),
        Box::new(|tx| tx.inputs[1].asset = id(9)),
        Box::new(|tx| tx.inputs[1].amount = 999),
        Box::new(|tx| tx.inputs[0].asset = id(9)),
        Box::new(|tx| tx.inputs[0].amount = 2),
        Box::new(|tx| tx.outputs[0].asset = id(9)),
        Box::new(|tx| tx.outputs[0].amount = 2),
        Box::new(|tx| tx.outputs[1].amount = 501),
        Box::new(|tx| tx.outputs[1].asset = id(9)),
        Box::new(|tx| tx.outputs[1].script = s(true, 551)),
        Box::new(|tx| tx.outputs[1].script = s(false, 550)),
        Box::new(|tx| tx.outputs[2].amount = 541),
        Box::new(|tx| tx.outputs[2].script = plain(LF)),
        Box::new(|tx| tx.outputs[2].asset = id(9)),
        Box::new(|tx| tx.outputs[3].amount = 11),
        Box::new(|tx| tx.outputs[3].script = plain(FA)),
        Box::new(|tx| { tx.outputs.truncate(3); }),
    ];
    for (i, f) in bad.iter().enumerate() {
        let tx = mutated(partial1_tx(), |x| f(x));
        let r = spend(&sel, tx).run();
        assert!(matches!(&r, Err(e) if e.stage == "execution"), "partial case {i}: {r:?}");
    }
    // x bounds
    spend(&partial(1100, 0), partial1_tx()).rejects();
    spend(&partial(1100, 1100), partial1_tx()).rejects();
    spend(&partial(1100, 1101), partial1_tx()).rejects();
    // debt witness inconsistent with collateral: c + U(T-d) != C
    spend(&partial(1000, 550), partial1_tx()).rejects();
    // d > T: T - d borrows
    spend(&partial(1101, 550), mutated(partial1_tx(), |tx| tx.inputs[1].script = s(true, 1101))).rejects();
}

#[test]
fn partial_vault_inputs_are_checked_when_paid() {
    let sel = partial(550, 275);
    let bad: Vec<Box<dyn Fn(&mut Tx)>> = vec![
        Box::new(|tx| tx.inputs[2].script = plain(FA)),
        Box::new(|tx| tx.inputs[2].asset = id(9)),
        Box::new(|tx| { tx.inputs.truncate(2); }),
        Box::new(|tx| tx.outputs[2].amount = 814),
        Box::new(|tx| tx.outputs[2].script = plain(LF)),
        Box::new(|tx| tx.outputs[2].asset = id(9)),
    ];
    for (i, f) in bad.iter().enumerate() {
        let r = spend(&sel, mutated(partial2_tx(), |x| f(x))).run();
        assert!(matches!(&r, Err(e) if e.stage == "execution"), "partial2 case {i}: {r:?}");
    }
    // finalized protocol vault: no protocol input or output is required or inspected
    spend(&sel, mutated(partial2_tx(), |tx| tx.outputs.push(out(PA, 7, plain(3))))).accepts();

    let sel = partial(1050, 100);
    let bad: Vec<Box<dyn Fn(&mut Tx)>> = vec![
        Box::new(|tx| tx.inputs[3].script = plain(FF)),
        Box::new(|tx| tx.inputs[3].asset = id(9)),
        Box::new(|tx| { tx.inputs.truncate(3); }),
        Box::new(|tx| tx.outputs[3].amount = 9),
        Box::new(|tx| tx.outputs[3].script = plain(FA)),
        Box::new(|tx| tx.outputs[2].amount = 139),
        Box::new(|tx| tx.outputs[2].script = plain(LF)),
        Box::new(|tx| tx.inputs[2].amount = 44),
    ];
    for (i, f) in bad.iter().enumerate() {
        let r = spend(&sel, mutated(partial4_tx(), |x| f(x))).run();
        assert!(matches!(&r, Err(e) if e.stage == "execution"), "partial4 case {i}: {r:?}");
    }
}

#[test]
fn rounding_inconsistency_is_preserved() {
    // After partial4 the collateral is 865 at d=950; cumulative U(150)=136 so 865+136 != 1000.
    let next = t(
        1,
        vec![inp(BN, 1, any()), inp(CA, 865, s(true, 950)), inp(PA, 140, plain(LA))],
        vec![out(BN, 1, any()), out(CA, 700, s(true, 450)), out(PA, 640, plain(LA))],
    );
    spend(&partial(950, 500), next.clone()).rejects();
    spend(&full(950), mutated(next, |tx| tx.outputs[0] = burn(BN, 1))).rejects();
}

// ---------- full repayment ----------

#[test]
fn full_paths() {
    spend(&full(1100), full1_tx()).accepts();
    spend(&full(550), full2_tx()).accepts();
    spend(&full(1050), full3_tx()).accepts();
    // no time condition, even after expiration
    spend(&full(1100), mutated(full1_tx(), |tx| tx.locktime = 900_000)).accepts();
}

#[test]
fn full_rejections() {
    let bad: Vec<Box<dyn Fn(&mut Tx)>> = vec![
        Box::new(|tx| tx.index = 0),
        Box::new(|tx| tx.outputs[0].script = any()),
        Box::new(|tx| tx.outputs[0].asset = id(9)),
        Box::new(|tx| tx.inputs[0].amount = 2),
        Box::new(|tx| tx.outputs[1].amount = 1089),
        Box::new(|tx| tx.outputs[1].script = plain(LA)),
        Box::new(|tx| tx.outputs[2].amount = 9),
        Box::new(|tx| tx.outputs[2].script = plain(FA)),
        Box::new(|tx| tx.inputs[1].amount = 1001),
        Box::new(|tx| { tx.outputs.truncate(2); }),
    ];
    for (i, f) in bad.iter().enumerate() {
        let r = spend(&full(1100), mutated(full1_tx(), |x| f(x))).run();
        assert!(matches!(&r, Err(e) if e.stage == "execution"), "full1 case {i}: {r:?}");
    }
    let bad: Vec<Box<dyn Fn(&mut Tx)>> = vec![
        Box::new(|tx| tx.inputs[2].script = plain(LF)),
        Box::new(|tx| { tx.inputs.truncate(2); }),
        Box::new(|tx| tx.outputs[1].amount = 1089),
        Box::new(|tx| tx.outputs[1].script = plain(LA)),
    ];
    for (i, f) in bad.iter().enumerate() {
        let r = spend(&full(550), mutated(full2_tx(), |x| f(x))).run();
        assert!(matches!(&r, Err(e) if e.stage == "execution"), "full2 case {i}: {r:?}");
    }
    // protocol input needed when protocol_paid < Q(I)
    spend(&full(1050), mutated(full3_tx(), |tx| { tx.inputs.truncate(3); })).rejects();
    spend(&full(1050), mutated(full3_tx(), |tx| tx.outputs[2].amount = 9)).rejects();
}

// ---------- liquidation ----------

#[test]
fn liquidation_path() {
    spend(&liquidate(1100), liq_tx()).accepts(); // equality at E
    spend(&liquidate(1100), mutated(liq_tx(), |tx| tx.locktime = E + 1)).accepts();
    // later debt state
    let tx = Tx {
        locktime: E,
        ..t(0, vec![inp(CA, 500, s(true, 550)), inp(LN, 1, any())], vec![burn(LN, 1)])
    };
    spend(&liquidate(550), tx).accepts();
}

#[test]
fn liquidation_rejections() {
    spend(&liquidate(1100), mutated(liq_tx(), |tx| tx.locktime = E - 1)).rejects();
    spend(&liquidate(1100), mutated(liq_tx(), |tx| tx.locktime = 0)).rejects();
    // time-based lock is not a height
    spend(&liquidate(1100), mutated(liq_tx(), |tx| tx.locktime = 500_000_000)).rejects();
    // all sequences final => effective lock is zero
    spend(&liquidate(1100), mutated(liq_tx(), |tx| for i in tx.inputs.iter_mut() { i.sequence = 0xffff_ffff })).rejects();
    let bad: Vec<Box<dyn Fn(&mut Tx)>> = vec![
        Box::new(|tx| tx.index = 1),
        Box::new(|tx| tx.inputs[0].script = s(false, 1100)),
        Box::new(|tx| tx.inputs[0].script = s(true, 1000)),
        Box::new(|tx| tx.inputs[0].amount = 999),
        Box::new(|tx| tx.inputs[0].asset = id(9)),
        Box::new(|tx| tx.inputs[1].asset = id(9)),
        Box::new(|tx| tx.inputs[1].amount = 2),
        Box::new(|tx| tx.outputs[0].script = any()),
        Box::new(|tx| tx.outputs[0].asset = id(9)),
        Box::new(|tx| tx.outputs[0].amount = 2),
        Box::new(|tx| { tx.outputs.clear(); }),
    ];
    for (i, f) in bad.iter().enumerate() {
        let r = spend(&liquidate(1100), mutated(liq_tx(), |x| f(x))).run();
        assert!(matches!(&r, Err(e) if e.stage == "execution"), "liq case {i}: {r:?}");
    }
}

// ---------- selector / state binding ----------

#[test]
fn state_script_is_bound_to_this_program() {
    // a script derived with a different CMR is not accepted
    let other = state(&[7u8; 32], false, 1100);
    spend(ACCEPT, mutated(accept_tx(), |tx| tx.inputs[0].script = other.clone())).rejects();
}

#[test]
fn branch_selectors_are_exclusive() {
    spend(ACCEPT, cancel_tx()).rejects();
    spend(CANCEL, accept_tx()).rejects();
    spend(&liquidate(1100), accept_tx()).rejects();
}
