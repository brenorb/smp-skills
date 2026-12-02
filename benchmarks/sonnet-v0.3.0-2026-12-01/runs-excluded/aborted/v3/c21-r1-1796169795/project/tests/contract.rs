mod common;
use common::{Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::simplicity::bitcoin::secp256k1;
use std::cell::Cell;

const SOURCE: &str = include_str!("../simf/contract.simf");
const CA: [u8; 32] = [0xc1; 32];
const PA: [u8; 32] = [0xa1; 32];
const BN: [u8; 32] = [0xb1; 32];
const LN: [u8; 32] = [0x1e; 32];
const IK: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
const NULL: [u8; 6] = [0x6a, 0x04, 0xde, 0xad, 0xbe, 0xef];

fn ph() -> Vec<u8> { vec![0x51, 0x01] }
fn la() -> Vec<u8> { vec![0x51, 0x02] }
fn lf() -> Vec<u8> { vec![0x51, 0x03] }
fn fa() -> Vec<u8> { vec![0x51, 0x04] }
fn ff() -> Vec<u8> { vec![0x51, 0x05] }
fn other() -> Vec<u8> { vec![0x51, 0x77] }
fn hx(b: &[u8]) -> String { format!("0x{}", hex::encode(b)) }
fn sh(s: &[u8]) -> String { hx(&sha256(s)) }

#[derive(Clone, Copy)]
struct Cfg { c: u64, p: u64, r: u64, e: u32 }
impl Cfg {
    fn std() -> Self { Cfg { c: 1000, p: 1000, r: 1000, e: 500 } }
    fn spend(&self, sel: &str) -> Spend<'static> {
        Spend::new(SOURCE)
            .param("CA", &hx(&CA)).param("C", &self.c.to_string())
            .param("PA", &hx(&PA)).param("P", &self.p.to_string())
            .param("R", &self.r.to_string()).param("E", &self.e.to_string())
            .param("BN", &hx(&BN)).param("LN", &hx(&LN))
            .param("PH", &sh(&ph())).param("LA", &sh(&la())).param("LF", &sh(&lf()))
            .param("FA", &sh(&fa())).param("FF", &sh(&ff()))
            .witness("SELECTOR", sel)
    }
    fn leaf(&self) -> [u8; 32] {
        let cell = Cell::new([0u8; 32]);
        let _ = self.spend("Left(Left(()))").message(|env| {
            cell.set(env.jet("tapleaf_hash").try_into().unwrap());
            [1; 32]
        }).run();
        cell.get()
    }
    // independent computation of S(a,d) as a full scriptPubKey
    fn state(&self, a: bool, d: u64) -> Vec<u8> {
        let tag = |t: &str, parts: &[&[u8]]| {
            let th = sha256(t.as_bytes());
            let mut v = [th.to_vec(), th.to_vec()].concat();
            for p in parts { v.extend_from_slice(p); }
            sha256(&v)
        };
        let word = |v: u64| { let mut w = [0u8; 32]; w[24..].copy_from_slice(&v.to_be_bytes()); w };
        let la_ = tag("TapData/elements", &[&word(a as u64)]);
        let ld = tag("TapData/elements", &[&word(d)]);
        let branch = |x: [u8; 32], y: [u8; 32]| {
            if x <= y { tag("TapBranch/elements", &[&x, &y]) } else { tag("TapBranch/elements", &[&y, &x]) }
        };
        let root = branch(branch(self.leaf(), la_), ld);
        let ik = hex::decode(IK).unwrap();
        let t = tag("TapTweak/elements", &[&ik, &root]);
        let secp = secp256k1::Secp256k1::new();
        let pk = secp256k1::XOnlyPublicKey::from_slice(&ik).unwrap();
        let sc = secp256k1::Scalar::from_be_bytes(t).unwrap();
        let x = pk.add_tweak(&secp, &sc).unwrap().0.serialize();
        [vec![0x51, 0x20], x.to_vec()].concat()
    }
    fn total(&self) -> u64 { self.p + self.p * self.r / 10000 }
}

fn inp(vout: u32, asset: [u8; 32], amount: u64, script: Vec<u8>) -> Input {
    Input { vout, asset, amount, script, ..Default::default() }
}
fn out(asset: [u8; 32], amount: u64, script: Vec<u8>) -> Output { Output { asset, amount, script } }
fn tx(index: usize, inputs: Vec<Input>, outputs: Vec<Output>) -> Tx {
    Tx { index, inputs, outputs, ..Default::default() }
}

// ---------- acceptance ----------
fn accept_tx(k: &Cfg) -> Tx {
    let t = k.total();
    tx(0,
        vec![inp(0, CA, k.c, k.state(false, t)), inp(1, LN, 1, other())],
        vec![out(CA, k.c, k.state(true, t)), out(PA, k.p, ph()), out(LN, 1, other())])
}
const ACC: &str = "Left(Left(()))";

#[test]
fn accept_ok() {
    let k = Cfg::std();
    k.spend(ACC).tx(accept_tx(&k)).accepts();
    // extra inputs/outputs, other scripts, versions, locktime are unrestricted
    let mut t = accept_tx(&k);
    t.version = 1; t.locktime = 12345;
    t.inputs.push(inp(2, [9; 32], 5, other()));
    t.outputs.push(out([8; 32], 3, other()));
    t.outputs[2].script = la(); // lender NFT script unconstrained
    k.spend(ACC).tx(t).accepts();
}

#[test]
fn accept_rejects() {
    let k = Cfg::std();
    let t = k.total();
    let mut cases: Vec<Tx> = vec![];
    let mut x = accept_tx(&k); x.inputs[0].asset = PA; cases.push(x);
    let mut x = accept_tx(&k); x.inputs[0].amount = k.c - 1; cases.push(x);
    let mut x = accept_tx(&k); x.inputs[0].script = k.state(true, t); cases.push(x); // active input
    let mut x = accept_tx(&k); x.inputs[0].script = k.state(false, t + 1); cases.push(x);
    let mut x = accept_tx(&k); x.outputs[0].script = k.state(false, t); cases.push(x); // still inactive
    let mut x = accept_tx(&k); x.outputs[0].amount = k.c - 1; cases.push(x);
    let mut x = accept_tx(&k); x.outputs[0].asset = PA; cases.push(x);
    let mut x = accept_tx(&k); x.outputs[1].amount = k.p - 1; cases.push(x);
    let mut x = accept_tx(&k); x.outputs[1].script = other(); cases.push(x);
    let mut x = accept_tx(&k); x.outputs[1].asset = CA; cases.push(x);
    let mut x = accept_tx(&k); x.inputs[1].asset = BN; cases.push(x);
    let mut x = accept_tx(&k); x.inputs[1].amount = 2; cases.push(x);
    let mut x = accept_tx(&k); x.outputs[2].amount = 2; cases.push(x);
    let mut x = accept_tx(&k); x.outputs[2].asset = BN; cases.push(x);
    let mut x = accept_tx(&k); x.outputs.truncate(2); cases.push(x); // missing output 2
    let mut x = accept_tx(&k); x.inputs.truncate(1); cases.push(x); // missing input 1
    let mut x = accept_tx(&k); x.index = 1; cases.push(x);
    for (n, c) in cases.into_iter().enumerate() {
        let r = k.spend(ACC).tx(c).run();
        assert!(matches!(&r, Err(f) if f.stage == "execution"), "case {n}: {r:?}");
    }
}

#[test]
fn accept_math_edges() {
    // product overflow in I = M(P,R,10000) rejects
    let k = Cfg { c: 1000, p: 1 << 63, r: 4, e: 500 };
    k.spend(ACC).tx(accept_tx(&Cfg::std())).rejects();
    // P+I overflow rejects: P=2^64-1, R=0 is fine (I=0); P=2^63,R=2 -> product 2^64 overflows
    let k = Cfg { c: 1000, p: 1 << 63, r: 2, e: 500 };
    k.spend(ACC).tx(accept_tx(&Cfg::std())).rejects();
    // P=0,R=0: T=0 (division by zero in U is not itself a rejection)
    let k = Cfg { c: 1000, p: 0, r: 0, e: 500 };
    let t = tx(0,
        vec![inp(0, CA, 1000, k.state(false, 0)), inp(1, LN, 1, other())],
        vec![out(CA, 1000, k.state(true, 0)), out(PA, 0, ph()), out(LN, 1, other())]);
    k.spend(ACC).tx(t).accepts();
}

// ---------- cancellation ----------
const CAN: &str = "Left(Right(()))";
fn cancel_tx(k: &Cfg) -> Tx {
    tx(0,
        vec![inp(0, CA, k.c, k.state(false, k.total())), inp(1, LN, 1, other()), inp(2, BN, 1, other())],
        vec![out(LN, 1, NULL.to_vec()), out(BN, 1, NULL.to_vec())])
}

#[test]
fn cancel_ok_and_rejects() {
    let k = Cfg::std();
    k.spend(CAN).tx(cancel_tx(&k)).accepts();
    let mut x = cancel_tx(&k); x.outputs.push(out([5; 32], 7, other())); x.version = 1; x.locktime = 9;
    k.spend(CAN).tx(x).accepts(); // no payout, deadline or signature required
    let mut cases = vec![];
    let mut x = cancel_tx(&k); x.outputs[0].script = other(); cases.push(x); // LN not burned
    let mut x = cancel_tx(&k); x.outputs[1].script = other(); cases.push(x); // BN not burned
    let mut x = cancel_tx(&k); x.outputs[0].amount = 2; cases.push(x);
    let mut x = cancel_tx(&k); x.outputs[1].asset = LN; cases.push(x);
    let mut x = cancel_tx(&k); x.outputs[0].asset = BN; cases.push(x);
    let mut x = cancel_tx(&k); x.inputs[1].asset = BN; cases.push(x);
    let mut x = cancel_tx(&k); x.inputs[2].asset = LN; cases.push(x);
    let mut x = cancel_tx(&k); x.inputs[0].script = k.state(true, k.total()); cases.push(x);
    let mut x = cancel_tx(&k); x.inputs[0].amount = k.c + 1; cases.push(x);
    let mut x = cancel_tx(&k); x.inputs[0].asset = PA; cases.push(x);
    let mut x = cancel_tx(&k); x.inputs.truncate(2); cases.push(x);
    let mut x = cancel_tx(&k); x.outputs.truncate(1); cases.push(x);
    let mut x = cancel_tx(&k); x.index = 1; cases.push(x);
    for (n, c) in cases.into_iter().enumerate() {
        let r = k.spend(CAN).tx(c).run();
        assert!(matches!(&r, Err(f) if f.stage == "execution"), "case {n}: {r:?}");
    }
}

// ---------- partial repayment ----------
fn partial_sel(d: u64, x: u64) -> String { format!("Right(Left(Left(({d}, {x}))))") }

/// Builds a partial repayment. `c` current collateral, vault inputs optional.
fn partial_tx(k: &Cfg, d: u64, x: u64, c: u64, c_out: u64, lender: (u64, u64, Vec<u8>), prot: Option<(u64, u64, Vec<u8>)>, lin: u64, pin: u64) -> Tx {
    let mut inputs = vec![inp(0, BN, 1, other()), inp(1, CA, c, k.state(true, d)), inp(2, PA, lin, la())];
    let mut outputs = vec![out(BN, 1, other()), out(CA, c_out, k.state(true, d - x)), out(PA, lender.1, lender.2)];
    let _ = lender.0;
    if let Some((_, amt, s)) = prot {
        inputs.push(inp(3, PA, pin, fa()));
        outputs.push(out(PA, amt, s));
    } else {
        inputs.push(inp(3, PA, pin, fa()));
        outputs.push(out(PA, 0, other()));
    }
    tx(1, inputs, outputs)
}

#[test]
fn partial_first_installment_finalizes_protocol_fee() {
    let k = Cfg::std();
    // d=1100,x=550: protocol_this=10 (==Q(I)) -> FF, lender 540 @LA, collateral 1000-500
    let t = partial_tx(&k, 1100, 550, 1000, 500, (0, 540, la()), Some((0, 10, ff())), 0, 0);
    k.spend(&partial_sel(1100, 550)).tx(t.clone()).accepts();
    // wrong successor script for protocol (FA instead of FF)
    let mut b = t.clone(); b.outputs[3].script = fa();
    k.spend(&partial_sel(1100, 550)).tx(b).rejects();
    // wrong lender script (LF)
    let mut b = t.clone(); b.outputs[2].script = lf();
    k.spend(&partial_sel(1100, 550)).tx(b).rejects();
    // lender amount off by one both ways
    for a in [539, 541] {
        let mut b = t.clone(); b.outputs[2].amount = a;
        k.spend(&partial_sel(1100, 550)).tx(b).rejects();
    }
    let mut b = t.clone(); b.outputs[3].amount = 9;
    k.spend(&partial_sel(1100, 550)).tx(b).rejects();
    // collateral release off
    for a in [499, 501] {
        let mut b = t.clone(); b.outputs[1].amount = a;
        k.spend(&partial_sel(1100, 550)).tx(b).rejects();
    }
    // collateral output successor state wrong
    let mut b = t.clone(); b.outputs[1].script = k.state(true, 1100);
    k.spend(&partial_sel(1100, 550)).tx(b).rejects();
    let mut b = t.clone(); b.outputs[1].script = k.state(false, 550);
    k.spend(&partial_sel(1100, 550)).tx(b).rejects();
    // BN not preserved
    let mut b = t.clone(); b.outputs[0].asset = LN;
    k.spend(&partial_sel(1100, 550)).tx(b).rejects();
    let mut b = t.clone(); b.inputs[0].amount = 2;
    k.spend(&partial_sel(1100, 550)).tx(b).rejects();
    // wrong current index
    let mut b = t.clone(); b.index = 0;
    k.spend(&partial_sel(1100, 550)).tx(b).rejects();
    // wrong d in the witness: state mismatch
    k.spend(&partial_sel(1000, 550)).tx(t.clone()).rejects();
    // unrelated changes: version / locktime / extra output / time are unrestricted (also after expiry)
    let mut b = t.clone(); b.version = 1; b.locktime = 1_000_000; b.outputs.push(out([3; 32], 1, other()));
    k.spend(&partial_sel(1100, 550)).tx(b).accepts();
}

#[test]
fn partial_bounds() {
    let k = Cfg::std();
    // x = 0, x = d, x > d
    for x in [0u64, 1100, 1200] {
        let t = partial_tx(&k, 1100, x, 1000, 1000, (0, 0, la()), Some((0, 0, ff())), 0, 0);
        k.spend(&partial_sel(1100, x)).tx(t).rejects();
    }
    // x = 1 and x = d-1 are valid shapes: x=1: fee_this=1, protocol_this=Q(1)=0, lender 1, collateral release U(1)=0
    let t = partial_tx(&k, 1100, 1, 1000, 1000, (0, 1, la()), Some((0, 0, fa())), 0, 0);
    k.spend(&partial_sel(1100, 1)).tx(t).accepts();
}

#[test]
fn partial_multi_step_rounding_chain() {
    let k = Cfg::std();
    // step 1: d=1100,x=50: protocol_this=Q(50)=5 (<10 -> FA), lender 45 @LA, release U(50)=45 -> c=955
    let t1 = partial_tx(&k, 1100, 50, 1000, 955, (0, 45, la()), Some((0, 5, fa())), 0, 0);
    k.spend(&partial_sel(1100, 50)).tx(t1).accepts();
    // wrong protocol script FF at this point rejects
    let t1b = partial_tx(&k, 1100, 50, 1000, 955, (0, 45, la()), Some((0, 5, ff())), 0, 0);
    k.spend(&partial_sel(1100, 50)).tx(t1b).rejects();
    // step 2: d=1050 (paid 50), c=955, validation 955+U(50)=1000. x=60:
    // fee_paid=50,pp=5,fee_left=50,fee_this=50,pt=5,total=10==Q(I)->FF; lender_this=55
    let t2 = partial_tx(&k, 1050, 60, 955, 901, (0, 100, la()), Some((0, 10, ff())), 45, 5);
    k.spend(&partial_sel(1050, 60)).tx(t2.clone()).accepts();
    // inconsistent collateral input is rejected by cumulative validation
    let mut bad = t2.clone(); bad.inputs[1].amount = 956;
    k.spend(&partial_sel(1050, 60)).tx(bad).rejects();
    // lender input must be PA at LA when paid>0
    let mut bad = t2.clone(); bad.inputs[2].script = lf();
    k.spend(&partial_sel(1050, 60)).tx(bad).rejects();
    let mut bad = t2.clone(); bad.inputs[2].asset = CA;
    k.spend(&partial_sel(1050, 60)).tx(bad).rejects();
    // protocol input must be PA at FA when protocol_paid<Q(I)
    let mut bad = t2.clone(); bad.inputs[3].script = ff();
    k.spend(&partial_sel(1050, 60)).tx(bad).rejects();
    let mut bad = t2.clone(); bad.inputs[3].asset = CA;
    k.spend(&partial_sel(1050, 60)).tx(bad).rejects();
    // successor lender amount is input + lender_this (not a reconstructed entitlement)
    let mut bad = t2.clone(); bad.outputs[2].amount = 99;
    k.spend(&partial_sel(1050, 60)).tx(bad).rejects();
    let mut bad = t2.clone(); bad.outputs[3].amount = 11;
    k.spend(&partial_sel(1050, 60)).tx(bad).rejects();
    // arbitrary lender input amount is accepted if successor adds correctly
    let mut alt = t2.clone(); alt.inputs[2].amount = 1000; alt.outputs[2].amount = 1055;
    k.spend(&partial_sel(1050, 60)).tx(alt).accepts();
}

#[test]
fn partial_after_protocol_final_skips_protocol_checks() {
    let k = Cfg::std();
    // d=550 (paid 550, protocol already final), c=500, x=275: lender 275; no protocol checks
    let t = partial_tx(&k, 550, 275, 500, 250, (0, 815, la()), None, 540, 0);
    let mut t = t;
    // protocol slots hold arbitrary data
    t.inputs[3] = inp(3, CA, 77, other());
    t.outputs[3] = out(CA, 1, other());
    k.spend(&partial_sel(550, 275)).tx(t.clone()).accepts();
    // and the protocol slots may be absent entirely
    let mut t2 = t.clone(); t2.inputs.truncate(3); t2.outputs.truncate(3);
    k.spend(&partial_sel(550, 275)).tx(t2).accepts();
    // lender still checked
    let mut bad = t.clone(); bad.outputs[2].amount = 814;
    k.spend(&partial_sel(550, 275)).tx(bad).rejects();
}

// ---------- full repayment ----------
const FULL1100: &str = "Right(Left(Right(1100)))";
fn full_tx(k: &Cfg, d: u64, c: u64, lender_in: u64, lender_out: u64, prot: Option<(u64, Vec<u8>)>) -> Tx {
    let mut inputs = vec![inp(0, BN, 1, other()), inp(1, CA, c, k.state(true, d))];
    let mut outputs = vec![out(BN, 1, NULL.to_vec()), out(PA, lender_out, lf())];
    if lender_in > 0 || d != k.total() { inputs.push(inp(2, PA, lender_in, la())); }
    if let Some((a, s)) = prot { outputs.push(out(PA, a, s)); }
    tx(1, inputs, outputs)
}

#[test]
fn full_from_untouched_loan() {
    let k = Cfg::std();
    // paid==0: no vault inputs inspected; lender 1090 @LF, protocol 10 @FF at output 2
    let t = full_tx(&k, 1100, 1000, 0, 1090, Some((10, ff())));
    assert_eq!(t.inputs.len(), 2);
    k.spend(FULL1100).tx(t.clone()).accepts();
    // expiration and locktime do not matter
    let mut a = t.clone(); a.locktime = 900; k.spend(FULL1100).tx(a).accepts();
    // output requirements
    let mut b = t.clone(); b.outputs[1].script = la(); k.spend(FULL1100).tx(b).rejects();
    let mut b = t.clone(); b.outputs[2].script = fa(); k.spend(FULL1100).tx(b).rejects();
    let mut b = t.clone(); b.outputs[1].amount = 1089; k.spend(FULL1100).tx(b).rejects();
    let mut b = t.clone(); b.outputs[2].amount = 11; k.spend(FULL1100).tx(b).rejects();
    let mut b = t.clone(); b.outputs.truncate(2); k.spend(FULL1100).tx(b).rejects(); // zero/any protocol output required
    let mut b = t.clone(); b.outputs[0].script = other(); k.spend(FULL1100).tx(b).rejects(); // BN not burned
    let mut b = t.clone(); b.outputs[0].asset = LN; k.spend(FULL1100).tx(b).rejects();
    let mut b = t.clone(); b.index = 0; k.spend(FULL1100).tx(b).rejects();
    let mut b = t.clone(); b.inputs[1].amount = 999; k.spend(FULL1100).tx(b).rejects();
    // wrong d witness
    k.spend("Right(Left(Right(1099)))").tx(t).rejects();
}

#[test]
fn full_after_installment() {
    let k = Cfg::std();
    // d=550, c=500, paid=550: fee_paid=100, pp=10, lender_this=550; lender in 540 -> 1090 @LF; no protocol checks
    let t = full_tx(&k, 550, 500, 540, 1090, None);
    k.spend("Right(Left(Right(550)))").tx(t.clone()).accepts();
    let mut b = t.clone(); b.outputs[1].script = la(); k.spend("Right(Left(Right(550)))").tx(b).rejects();
    let mut b = t.clone(); b.inputs[2].script = lf(); k.spend("Right(Left(Right(550)))").tx(b).rejects();
    let mut b = t.clone(); b.outputs[1].amount = 1089; k.spend("Right(Left(Right(550)))").tx(b).rejects();
    // chain end: d=275, c=250 (after partial 275 of 550)
    let t = full_tx(&k, 275, 250, 815, 1090, None);
    k.spend("Right(Left(Right(275)))").tx(t).accepts();
    // inconsistent collateral
    let t = full_tx(&k, 275, 251, 815, 1090, None);
    k.spend("Right(Left(Right(275)))").tx(t).rejects();
}

#[test]
fn full_with_unfinalized_protocol_fee() {
    let k = Cfg::std();
    // d=1050 (paid 50), c=955; x=d=1050: fee_paid=50,pp=5; fee_left=50; fee_this=50; pt=5; total 10 -> FF
    // lender_this=1045; lender in 45 -> 1090 @LF; protocol input 5@FA -> 10 @FF (output idx 2)
    let mut t = full_tx(&k, 1050, 955, 45, 1090, Some((10, ff())));
    t.inputs.push(inp(3, PA, 5, fa()));
    k.spend("Right(Left(Right(1050)))").tx(t.clone()).accepts();
    let mut b = t.clone(); b.outputs[2].amount = 9; k.spend("Right(Left(Right(1050)))").tx(b).rejects();
    let mut b = t.clone(); b.inputs[3].script = ff(); k.spend("Right(Left(Right(1050)))").tx(b).rejects();
    let mut b = t.clone(); b.inputs.truncate(3); k.spend("Right(Left(Right(1050)))").tx(b).rejects();
    let mut b = t.clone(); b.outputs[2].script = fa(); k.spend("Right(Left(Right(1050)))").tx(b).rejects();
}

#[test]
fn full_zero_debt_zero_principal() {
    // P=0,R=0: T=0, I=0, d=0; denominators of zero succeed with quotient 0 and no d>0 check
    let k = Cfg { c: 1000, p: 0, r: 0, e: 500 };
    let t = tx(1,
        vec![inp(0, BN, 1, other()), inp(1, CA, 1000, k.state(true, 0))],
        vec![out(BN, 1, NULL.to_vec()), out(PA, 0, lf()), out(PA, 0, ff())]);
    k.spend("Right(Left(Right(0)))").tx(t.clone()).accepts();
    let mut b = t.clone(); b.outputs[2].script = fa();
    k.spend("Right(Left(Right(0)))").tx(b).rejects();
}

// ---------- liquidation ----------
fn liq_tx(k: &Cfg, d: u64, c: u64, locktime: u32, sequence: u32) -> Tx {
    Tx {
        locktime,
        index: 0,
        inputs: vec![
            Input { sequence, ..inp(0, CA, c, k.state(true, d)) },
            inp(1, LN, 1, other()),
        ],
        outputs: vec![out(LN, 1, NULL.to_vec())],
        ..Default::default()
    }
}

#[test]
fn liquidation_boundaries() {
    let k = Cfg::std(); // E = 500
    let sel = "Right(Right(1100))";
    k.spend(sel).tx(liq_tx(&k, 1100, 1000, 500, 0xffff_fffe)).accepts(); // equality
    k.spend(sel).tx(liq_tx(&k, 1100, 1000, 501, 0xffff_fffe)).accepts();
    k.spend(sel).tx(liq_tx(&k, 1100, 1000, 499, 0xffff_fffe)).rejects();
    k.spend(sel).tx(liq_tx(&k, 1100, 1000, 0, 0xffff_fffe)).rejects();
    // final sequence: effective lock height is zero
    k.spend(sel).tx(liq_tx(&k, 1100, 1000, 500, 0xffff_ffff)).rejects();
    // time-based locktime does not satisfy a height lock
    k.spend(sel).tx(liq_tx(&k, 1100, 1000, 600_000_000, 0xffff_fffe)).rejects();
    // E=0: any transaction passes the lower bound
    let z = Cfg { e: 0, ..k };
    z.spend(sel).tx(liq_tx(&z, 1100, 1000, 0, 0xffff_ffff)).accepts();
}

#[test]
fn liquidation_requirements() {
    let k = Cfg::std();
    let sel = "Right(Right(1100))";
    let ok = || liq_tx(&k, 1100, 1000, 700, 0xffff_fffe);
    k.spend(sel).tx(ok()).accepts();
    let mut b = ok(); b.outputs[0].script = other(); k.spend(sel).tx(b).rejects();
    let mut b = ok(); b.outputs[0].asset = BN; k.spend(sel).tx(b).rejects();
    let mut b = ok(); b.inputs[1].asset = BN; k.spend(sel).tx(b).rejects();
    let mut b = ok(); b.inputs[0].script = k.state(false, 1100); k.spend(sel).tx(b).rejects();
    let mut b = ok(); b.inputs[0].amount = 999; k.spend(sel).tx(b).rejects();
    let mut b = ok(); b.inputs[0].asset = PA; k.spend(sel).tx(b).rejects();
    let mut b = ok(); b.index = 1; k.spend(sel).tx(b).rejects();
    // wrong d
    k.spend("Right(Right(1000))").tx(ok()).rejects();
    // partially repaid state validates cumulatively: d=550, c=500
    k.spend("Right(Right(550))").tx(liq_tx(&k, 550, 500, 700, 0xffff_fffe)).accepts();
    k.spend("Right(Right(550))").tx(liq_tx(&k, 550, 501, 700, 0xffff_fffe)).rejects();
    // no borrower NFT burn, vault update or signature needed: extra outputs fine
    let mut b = ok(); b.outputs.push(out([4; 32], 1, other())); k.spend(sel).tx(b).accepts();
}

// Documents the host mismatch: floor(x*c/d) vs U(x)
#[test]
fn host_release_mismatch_after_rounding() {
    let k = Cfg { c: 1000, p: 1000, r: 1000, e: 500 };
    // After x=50 at d=1100: c=955,d=1050. Host: floor(60*955/1050)=54; predicate U(60)=54 here.
    // Pick x=7: host floor(7*955/1050)=6, predicate U(7)=6. Use x=500: host floor(500*955/1050)=454,
    // predicate U(500)=454. A divergent example: x=1000: host=909, U(1000)=909. Find any x in a scan.
    let (c, d) = (955u64, 1050u64);
    let diff = (1..d).find(|x| x * c / d != x * 1000 / 1100).unwrap();
    assert!(diff > 0);
    // the predicate accepts only its own U(x): a host-computed release differing from it is rejected
    let host = diff * c / d;
    let mine = diff * 1000 / 1100;
    let fee = |x: u64| x; let _ = fee;
    let mut t = partial_tx(&k, 1050, diff, 955, c - mine, (0, 0, la()), Some((0, 0, ff())), 45, 5);
    // vault amounts are not what is under test; make them correct for this x via independent math
    // paid=50: fee_paid=50,pp=5,fee_left=50
    let fee_this = diff.min(50);
    let pt = fee_this * 1000 / 10000;
    let total = 5 + pt;
    let lscript = la();
    let pscript = if total == 10 { ff() } else { fa() };
    t.outputs[2] = out(PA, 45 + diff - pt, lscript);
    t.outputs[3] = out(PA, 5 + pt, pscript);
    if 5 < 10 { /* protocol input present */ }
    k.spend(&partial_sel(1050, diff)).tx(t.clone()).accepts();
    if host != mine {
        let mut bad = t; bad.outputs[1].amount = c - host;
        k.spend(&partial_sel(1050, diff)).tx(bad).rejects();
    }
}
