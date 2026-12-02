mod common;
use common::{Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::simplicity::bitcoin::secp256k1::{self, Scalar, XOnlyPublicKey};
use std::cell::RefCell;
use std::rc::Rc;

const SOURCE: &str = include_str!("../simf/contract.simf");

const CA: [u8; 32] = [0xc1; 32];
const PA: [u8; 32] = [0xa1; 32];
const BN: [u8; 32] = [0xb1; 32];
const LN: [u8; 32] = [0xe1; 32];
const OTHER: [u8; 32] = [0x77; 32];
const C: u64 = 1000;
const P: u64 = 10000;
const R: u64 = 1000;
const EXP: u32 = 500;
const I: u64 = 1000; // P*R/10000
const T: u64 = 11000;
const IKEY: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

fn script_of(tag: u8) -> Vec<u8> { vec![0x51, 0x01, tag] }
fn ph() -> Vec<u8> { script_of(1) }
fn la() -> Vec<u8> { script_of(2) }
fn lf() -> Vec<u8> { script_of(3) }
fn fa() -> Vec<u8> { script_of(4) }
fn ff() -> Vec<u8> { script_of(5) }

fn lit(b: &[u8]) -> String { format!("0x{}", hex::encode(b)) }
fn hlit(script: &[u8]) -> String { lit(&sha256(script)) }

fn base(sel: &str) -> Spend<'static> {
    Spend::new(SOURCE)
        .param("COLLATERAL_ASSET", &lit(&CA))
        .param("COLLATERAL", &C.to_string())
        .param("PRINCIPAL_ASSET", &lit(&PA))
        .param("PRINCIPAL", &P.to_string())
        .param("RATE_BPS", &R.to_string())
        .param("EXPIRATION", &EXP.to_string())
        .param("BORROWER_NFT", &lit(&BN))
        .param("LENDER_NFT", &lit(&LN))
        .param("PRINCIPAL_HASH", &hlit(&ph()))
        .param("LENDER_ACTIVE", &hlit(&la()))
        .param("LENDER_FINAL", &hlit(&lf()))
        .param("FEE_ACTIVE", &hlit(&fa()))
        .param("FEE_FINAL", &hlit(&ff()))
        .witness("SELECTOR", sel)
}

// Learn the executing leaf hash (depends on the instantiated program's CMR) from the environment.
fn leaf_hash() -> [u8; 32] {
    let cell: Rc<RefCell<Option<[u8; 32]>>> = Rc::new(RefCell::new(None));
    let c2 = cell.clone();
    let _ = base("Left(Left(()))")
        .message(move |env| {
            let v = env.jet("tapleaf_hash");
            let mut a = [0u8; 32];
            a.copy_from_slice(&v);
            *c2.borrow_mut() = Some(a);
            [0u8; 32]
        })
        .run();
    let v = cell.borrow().expect("leaf hash");
    v
}

fn tagged(tag: &str, data: &[u8]) -> [u8; 32] {
    let t = sha256(tag.as_bytes());
    sha256(&[t.as_slice(), t.as_slice(), data].concat())
}
fn tleaf(v: u64) -> [u8; 32] {
    let mut b = [0u8; 32];
    b[24..].copy_from_slice(&v.to_be_bytes());
    tagged("TapData", &b)
}
fn branch(a: [u8; 32], b: [u8; 32]) -> [u8; 32] {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    tagged("TapBranch/elements", &[lo, hi].concat())
}
/// Full scriptPubKey `5120 || tweaked_x` of state S(a, d).
fn state(leaf: [u8; 32], a: bool, d: u64) -> Vec<u8> {
    let root = branch(branch(leaf, tleaf(a as u64)), tleaf(d));
    let ik = hex::decode(IKEY).unwrap();
    let t = tagged("TapTweak/elements", &[ik.as_slice(), root.as_slice()].concat());
    let secp = secp256k1::Secp256k1::new();
    let (x, _) = XOnlyPublicKey::from_slice(&ik)
        .unwrap()
        .add_tweak(&secp, &Scalar::from_be_bytes(t).unwrap())
        .unwrap();
    [vec![0x51, 0x20], x.serialize().to_vec()].concat()
}

fn inp(asset: [u8; 32], amount: u64, script: Vec<u8>) -> Input {
    Input { asset, amount, script, ..Default::default() }
}
fn out(asset: [u8; 32], amount: u64, script: Vec<u8>) -> Output {
    Output { asset, amount, script }
}
fn burn_out(asset: [u8; 32]) -> Output {
    out(asset, 1, vec![0x6a, 0x04, 0xde, 0xad, 0xbe, 0xef])
}
fn fee() -> Output { Output::fee(1000) }

fn u_(x: u64) -> u64 { ((x as u128 * C as u128) / T as u128) as u64 }
fn q_(x: u64) -> u64 { x / 10 }

struct Plan { lt: u64, pt: u64, paid: u64, lfinal: bool, pfinal: bool, prot_needed: bool }
fn plan(d: u64, x: u64) -> Plan {
    let paid = T - d;
    let fee_paid = I.min(paid);
    let pp = q_(fee_paid);
    let fee_this = (I - fee_paid).min(x);
    let pt = q_(fee_this);
    Plan {
        lt: x - pt,
        pt,
        paid,
        lfinal: d == x,
        pfinal: pp + pt == q_(I),
        prot_needed: paid > 0 && pp < q_(I),
    }
}

const LAMT: u64 = 5000;
const FAMT: u64 = 70;

fn sel_partial(d: u64, x: u64) -> String { format!("Right(Left(Left(({d}, {x}))))") }
fn sel_full(d: u64) -> String { format!("Right(Left(Right({d})))") }
fn sel_liq(d: u64) -> String { format!("Right(Right({d}))") }

/// Valid repayment transaction (partial if x<d, full if x==d) for the collateral state with debt d.
fn repay_tx(leaf: [u8; 32], d: u64, x: u64) -> Tx {
    let p = plan(d, x);
    let cin = C - u_(T - d);
    let ls = if p.lfinal { lf() } else { la() };
    let ps = if p.pfinal { ff() } else { fa() };
    let full = d == x;
    let mut inputs = vec![
        inp(BN, 1, vec![0x51]),
        inp(CA, cin, state(leaf, true, d)),
        inp(PA, LAMT, la()),
        inp(PA, FAMT, fa()),
    ];
    if p.paid == 0 {
        inputs[2] = inp(PA, 1, vec![0x51]); // vault inputs are not inspected when paid == 0
        inputs[3] = inp(PA, 1, vec![0x51]);
    }
    let lamt_out = if p.paid == 0 { p.lt } else { LAMT + p.lt };
    let famt_out = if p.paid == 0 { p.pt } else { FAMT + p.pt };
    let outputs = if full {
        let mut o = vec![burn_out(BN), out(PA, lamt_out, ls)];
        if p.paid == 0 || p.prot_needed {
            o.push(out(PA, famt_out, ps));
        }
        o.push(fee());
        o
    } else {
        let mut o = vec![
            out(BN, 1, vec![0x52]),
            out(CA, cin - u_(x), state(leaf, true, d - x)),
            out(PA, lamt_out, ls),
        ];
        if p.paid == 0 || p.prot_needed {
            o.push(out(PA, famt_out, ps));
        }
        o.push(fee());
        o
    };
    Tx { inputs, outputs, index: 1, ..Default::default() }
}

fn accept_tx(leaf: [u8; 32]) -> Tx {
    Tx {
        inputs: vec![inp(CA, C, state(leaf, false, T)), inp(LN, 1, vec![0x51])],
        outputs: vec![
            out(CA, C, state(leaf, true, T)),
            out(PA, P, ph()),
            out(LN, 1, vec![0x99]),
            fee(),
        ],
        ..Default::default()
    }
}
fn cancel_tx(leaf: [u8; 32]) -> Tx {
    Tx {
        inputs: vec![inp(CA, C, state(leaf, false, T)), inp(LN, 1, vec![0x51]), inp(BN, 1, vec![0x51])],
        outputs: vec![burn_out(LN), burn_out(BN), fee()],
        ..Default::default()
    }
}
fn liq_tx(leaf: [u8; 32], d: u64, c: u64, lock: u32, seq: u32) -> Tx {
    Tx {
        inputs: vec![
            Input { sequence: seq, ..inp(CA, c, state(leaf, true, d)) },
            inp(LN, 1, vec![0x51]),
        ],
        outputs: vec![burn_out(LN), fee()],
        locktime: lock,
        ..Default::default()
    }
}

const ACCEPT: &str = "Left(Left(()))";
const CANCEL: &str = "Left(Right(()))";

#[test]
fn state_script_model_matches_contract() {
    // Acceptance accepting proves the independent Rust model of S(a,d) equals the contract's.
    let leaf = leaf_hash();
    base(ACCEPT).tx(accept_tx(leaf)).accepts();
}

#[test]
fn acceptance() {
    let leaf = leaf_hash();
    let ok = accept_tx(leaf);
    base(ACCEPT).tx(ok.clone()).accepts();
    // unrestricted: LN scripts, extra inputs/outputs, no expiry, versions
    let mut t = ok.clone();
    t.inputs.push(inp(OTHER, 5, vec![0x51]));
    t.outputs.push(out(OTHER, 5, vec![0x53]));
    t.version = 1;
    base(ACCEPT).tx(t).accepts();
    // wrong index
    let mut t = ok.clone();
    t.inputs.swap(0, 1);
    base(ACCEPT).tx(t).rejects();
    let mut t = ok.clone();
    t.index = 1;
    base(ACCEPT).tx(t).rejects();
    // collateral amount / asset / script
    let mut t = ok.clone();
    t.inputs[0].amount = C - 1;
    base(ACCEPT).tx(t).rejects();
    let mut t = ok.clone();
    t.inputs[0].asset = OTHER;
    base(ACCEPT).tx(t).rejects();
    let mut t = ok.clone();
    t.inputs[0].script = state(leaf, true, T); // already active
    base(ACCEPT).tx(t).rejects();
    let mut t = ok.clone();
    t.inputs[0].script = state(leaf, false, T - 1);
    base(ACCEPT).tx(t).rejects();
    // output 0 must be active state with C
    let mut t = ok.clone();
    t.outputs[0].script = state(leaf, false, T);
    base(ACCEPT).tx(t).rejects();
    let mut t = ok.clone();
    t.outputs[0].amount = C - 1;
    base(ACCEPT).tx(t).rejects();
    // principal output
    let mut t = ok.clone();
    t.outputs[1].amount = P - 1;
    base(ACCEPT).tx(t).rejects();
    let mut t = ok.clone();
    t.outputs[1].script = script_of(9);
    base(ACCEPT).tx(t).rejects();
    let mut t = ok.clone();
    t.outputs[1].asset = OTHER;
    base(ACCEPT).tx(t).rejects();
    // lender NFT in and out
    let mut t = ok.clone();
    t.inputs[1].asset = OTHER;
    base(ACCEPT).tx(t).rejects();
    let mut t = ok.clone();
    t.inputs[1].amount = 2;
    base(ACCEPT).tx(t).rejects();
    let mut t = ok.clone();
    t.outputs[2].amount = 2;
    base(ACCEPT).tx(t).rejects();
    let mut t = ok.clone();
    t.outputs[2].asset = OTHER;
    base(ACCEPT).tx(t).rejects();
    // missing output 2
    let mut t = ok.clone();
    t.outputs.remove(2);
    base(ACCEPT).tx(t).rejects();
}

#[test]
fn cancellation() {
    let leaf = leaf_hash();
    let ok = cancel_tx(leaf);
    base(CANCEL).tx(ok.clone()).accepts();
    // collateral destination, expiry and signatures are unconstrained; extras allowed
    let mut t = ok.clone();
    t.outputs.push(out(CA, C, vec![0x55]));
    base(CANCEL).tx(t).accepts();
    let mut t = ok.clone();
    t.index = 1;
    base(CANCEL).tx(t).rejects();
    let mut t = ok.clone();
    t.inputs[0].script = state(leaf, true, T);
    base(CANCEL).tx(t).rejects();
    let mut t = ok.clone();
    t.inputs[0].amount = C + 1;
    base(CANCEL).tx(t).rejects();
    // LN burn must be OP_RETURN datum output preserving asset and amount
    let mut t = ok.clone();
    t.outputs[0].script = vec![0x52];
    base(CANCEL).tx(t).rejects();
    let mut t = ok.clone();
    t.outputs[0].amount = 2;
    base(CANCEL).tx(t).rejects();
    let mut t = ok.clone();
    t.outputs[0].asset = OTHER;
    base(CANCEL).tx(t).rejects();
    let mut t = ok.clone();
    t.inputs[1].asset = BN;
    base(CANCEL).tx(t).rejects();
    // BN burn
    let mut t = ok.clone();
    t.outputs[1].script = vec![0x52];
    base(CANCEL).tx(t).rejects();
    let mut t = ok.clone();
    t.outputs[1].asset = LN;
    base(CANCEL).tx(t).rejects();
    let mut t = ok.clone();
    t.inputs[2].amount = 2;
    base(CANCEL).tx(t).rejects();
    let mut t = ok.clone();
    t.outputs.truncate(1);
    base(CANCEL).tx(t).rejects();
}

#[test]
fn partial_repayments_accept() {
    let leaf = leaf_hash();
    // (d, x): fresh loan; interest fully repaid earlier (no protocol branch); interest partly repaid
    for (d, x) in [(11000u64, 4000u64), (7000, 2000), (10500, 300), (11000, 1), (2, 1), (11000, 10999)] {
        let tx = repay_tx(leaf, d, x);
        base(&sel_partial(d, x)).tx(tx).accepts();
    }
}

#[test]
fn partial_repayment_values() {
    // sanity of the independent plan against hand-computed numbers in the spec walk-through
    let p = plan(11000, 4000);
    assert_eq!((p.pt, p.lt, p.pfinal, p.lfinal), (100, 3900, true, false));
    let p = plan(7000, 2000);
    assert_eq!((p.pt, p.lt, p.pfinal, p.prot_needed), (0, 2000, true, false));
    let p = plan(10500, 300);
    assert_eq!((p.pt, p.lt, p.pfinal, p.prot_needed), (30, 270, false, true));
}

#[test]
fn partial_repayment_rejections() {
    let leaf = leaf_hash();
    let (d, x) = (10500u64, 300u64);
    let ok = repay_tx(leaf, d, x);
    let sel = sel_partial(d, x);
    base(&sel).tx(ok.clone()).accepts();
    // x bounds
    for bad in [0u64, d, d + 1] {
        let tx = repay_tx(leaf, d, 300);
        base(&sel_partial(d, bad)).tx(tx).rejects();
    }
    // wrong executing index
    let mut t = ok.clone();
    t.index = 0;
    base(&sel).tx(t).rejects();
    // lying debt witness (state script mismatch)
    base(&sel_partial(d + 1, x)).tx(ok.clone()).rejects();
    // collateral amount inconsistent with cumulative paid
    let mut t = ok.clone();
    t.inputs[1].amount += 1;
    base(&sel).tx(t).rejects();
    let mut t = ok.clone();
    t.inputs[1].asset = OTHER;
    base(&sel).tx(t).rejects();
    // collateral successor
    let mut t = ok.clone();
    t.outputs[1].amount += 1;
    base(&sel).tx(t).rejects();
    let mut t = ok.clone();
    t.outputs[1].amount -= 1;
    base(&sel).tx(t).rejects();
    let mut t = ok.clone();
    t.outputs[1].script = state(leaf, true, d - x + 1);
    base(&sel).tx(t).rejects();
    let mut t = ok.clone();
    t.outputs[1].script = state(leaf, false, d - x);
    base(&sel).tx(t).rejects();
    let mut t = ok.clone();
    t.outputs[1].asset = OTHER;
    base(&sel).tx(t).rejects();
    // BN preserved
    let mut t = ok.clone();
    t.outputs[0].amount = 2;
    base(&sel).tx(t).rejects();
    let mut t = ok.clone();
    t.outputs[0].asset = OTHER;
    base(&sel).tx(t).rejects();
    let mut t = ok.clone();
    t.inputs[0].amount = 2;
    base(&sel).tx(t).rejects();
    // lender vault
    let mut t = ok.clone();
    t.outputs[2].amount += 1;
    base(&sel).tx(t).rejects();
    let mut t = ok.clone();
    t.outputs[2].script = lf();
    base(&sel).tx(t).rejects();
    let mut t = ok.clone();
    t.inputs[2].script = lf();
    base(&sel).tx(t).rejects();
    let mut t = ok.clone();
    t.inputs[2].asset = OTHER;
    base(&sel).tx(t).rejects();
    // protocol vault (active input needed, interest not fully paid)
    let mut t = ok.clone();
    t.outputs[3].amount += 1;
    base(&sel).tx(t).rejects();
    let mut t = ok.clone();
    t.outputs[3].script = ff();
    base(&sel).tx(t).rejects();
    let mut t = ok.clone();
    t.inputs[3].script = ff();
    base(&sel).tx(t).rejects();
    let mut t = ok.clone();
    t.outputs.remove(3);
    base(&sel).tx(t).rejects();
    // extras are fine
    let mut t = ok.clone();
    t.inputs.push(inp(OTHER, 9, vec![0x51]));
    t.outputs.push(out(OTHER, 9, vec![0x51]));
    t.locktime = 123456;
    base(&sel).tx(t).accepts();
}

#[test]
fn partial_when_interest_fully_paid_skips_protocol_vault() {
    let leaf = leaf_hash();
    let (d, x) = (7000u64, 2000u64);
    let sel = sel_partial(d, x);
    let ok = repay_tx(leaf, d, x); // no protocol output at all
    base(&sel).tx(ok.clone()).accepts();
    // garbage protocol input/output is not inspected either
    let mut t = ok.clone();
    t.outputs.insert(3, out(OTHER, 42, vec![0x44]));
    base(&sel).tx(t).accepts();
    // lender input required (paid > 0)
    let mut t = ok.clone();
    t.inputs[2].script = vec![0x51];
    base(&sel).tx(t).rejects();
}

#[test]
fn first_installment_requires_zero_valued_outputs_and_ignores_inputs() {
    let leaf = leaf_hash();
    // d = T, x small: fee_this = min(1000, 5)=5, pt = 0 -> zero-valued protocol output still required
    let (d, x) = (11000u64, 5u64);
    let sel = sel_partial(d, x);
    let ok = repay_tx(leaf, d, x);
    assert_eq!(ok.outputs[3].amount, 0);
    base(&sel).tx(ok.clone()).accepts();
    let mut t = ok.clone();
    t.outputs.remove(3);
    base(&sel).tx(t).rejects();
    let mut t = ok.clone();
    t.outputs[3].amount = 1;
    base(&sel).tx(t).rejects();
    // lender output: amount lt only, not input + lt
    let mut t = ok.clone();
    t.outputs[2].amount += 1;
    base(&sel).tx(t).rejects();
    // fewer inputs than 4 is fine when paid == 0
    let mut t = ok.clone();
    t.inputs.truncate(2);
    base(&sel).tx(t).accepts();
}

#[test]
fn full_repayments() {
    let leaf = leaf_hash();
    for d in [11000u64, 500, 1, 10000, 10001, 0] {
        let tx = repay_tx(leaf, d, d);
        base(&sel_full(d)).tx(tx).accepts();
    }
    let d = 500u64;
    let sel = sel_full(d);
    let ok = repay_tx(leaf, d, d);
    // current index must be 1
    let mut t = ok.clone();
    t.index = 0;
    base(&sel).tx(t).rejects();
    // BN burn
    let mut t = ok.clone();
    t.outputs[0].script = vec![0x52];
    base(&sel).tx(t).rejects();
    let mut t = ok.clone();
    t.outputs[0].asset = OTHER;
    base(&sel).tx(t).rejects();
    let mut t = ok.clone();
    t.inputs[0].amount = 2;
    base(&sel).tx(t).rejects();
    // lender vault final
    let mut t = ok.clone();
    t.outputs[1].script = la();
    base(&sel).tx(t).rejects();
    let mut t = ok.clone();
    t.outputs[1].amount += 1;
    base(&sel).tx(t).rejects();
    // collateral not validated against wrong amount
    let mut t = ok.clone();
    t.inputs[1].amount += 1;
    base(&sel).tx(t).rejects();
    // after expiry still fine (no time condition)
    let mut t = ok.clone();
    t.locktime = 900;
    t.inputs[0].sequence = 0;
    base(&sel).tx(t).accepts();
    // d = T: fresh loan fully repaid with zero-paid branch
    let ok = repay_tx(leaf, 11000, 11000);
    assert_eq!(ok.outputs[1].amount, 10900);
    assert_eq!(ok.outputs[2].amount, 100);
    let sel = sel_full(11000);
    let mut t = ok.clone();
    t.outputs[2].amount = 99;
    base(&sel).tx(t).rejects();
    let mut t = ok.clone();
    t.outputs[2].script = fa();
    base(&sel).tx(t).rejects();
    let mut t = ok.clone();
    t.outputs[1].script = la();
    base(&sel).tx(t).rejects();
    // d = 10500 full: protocol vault active input + partially interest => FA/FF decided by totals
    let ok = repay_tx(leaf, 10500, 10500);
    let sel = sel_full(10500);
    base(&sel).tx(ok.clone()).accepts();
    let mut t = ok.clone();
    t.outputs[2].script = if t.outputs[2].script == ff() { fa() } else { ff() };
    base(&sel).tx(t).rejects();
}

#[test]
fn liquidation() {
    let leaf = leaf_hash();
    let d = 7000u64;
    let c = C - u_(T - d);
    let sel = sel_liq(d);
    // lock height boundary: below, at, above
    base(&sel).tx(liq_tx(leaf, d, c, EXP, 0)).accepts();
    base(&sel).tx(liq_tx(leaf, d, c, EXP + 1, 0)).accepts();
    base(&sel).tx(liq_tx(leaf, d, c, EXP - 1, 0)).rejects();
    base(&sel).tx(liq_tx(leaf, d, c, 0, 0)).rejects();
    // final sequence disables the lock
    let mut allfinal = liq_tx(leaf, d, c, EXP, 0xffff_ffff);
    allfinal.inputs[1].sequence = 0xffff_ffff;
    base(&sel).tx(allfinal).rejects();
    // another input being nonfinal is enough (aggregate over inputs)
    base(&sel).tx(liq_tx(leaf, d, c, EXP, 0xffff_ffff)).accepts();
    // a time-based lock is not a height
    base(&sel).tx(liq_tx(leaf, d, c, 500_000_000, 0)).rejects();
    // collateral validation
    base(&sel).tx(liq_tx(leaf, d, c + 1, EXP, 0)).rejects();
    base(&sel_liq(d + 1)).tx(liq_tx(leaf, d, c, EXP, 0)).rejects();
    // fresh loan state T
    base(&sel_liq(T)).tx(liq_tx(leaf, T, C, EXP, 0)).accepts();
    // inactive state cannot be liquidated
    let mut t = liq_tx(leaf, d, c, EXP, 0);
    t.inputs[0].script = state(leaf, false, d);
    base(&sel).tx(t).rejects();
    // LN burn
    let mut t = liq_tx(leaf, d, c, EXP, 0);
    t.outputs[0].script = vec![0x52];
    base(&sel).tx(t).rejects();
    let mut t = liq_tx(leaf, d, c, EXP, 0);
    t.inputs[1].asset = BN;
    base(&sel).tx(t).rejects();
    let mut t = liq_tx(leaf, d, c, EXP, 0);
    t.outputs[0].amount = 2;
    base(&sel).tx(t).rejects();
    // wrong index
    let mut t = liq_tx(leaf, d, c, EXP, 0);
    t.index = 1;
    base(&sel).tx(t).rejects();
    // no BN burn, vault update or collateral payout required; extra outputs allowed
    let mut t = liq_tx(leaf, d, c, EXP, 0);
    t.outputs.push(out(CA, c, vec![0x31]));
    base(&sel).tx(t).accepts();
}

#[test]
fn installment_rounding_can_strand_collateral() {
    let leaf = leaf_hash();
    // Two partials of 6 each release U(6)=0 collateral; each is accepted locally.
    let t1 = repay_tx(leaf, 11000, 6);
    base(&sel_partial(11000, 6)).tx(t1).accepts();
    let t2 = repay_tx(leaf, 10994, 6);
    base(&sel_partial(10994, 6)).tx(t2).accepts();
    // State (d=10988, c=1000): cumulative U(12)=1 so validation fails -> stuck, e.g. liquidation rejects.
    let tx = liq_tx(leaf, 10988, 1000, EXP, 0);
    base(&sel_liq(10988)).tx(tx).rejects();
    // Host-style proportional release floor(x*c/d) differs from U(x): 6*1000/10994=0 here, but
    // for d=11000,x=11 it would be 1 = U(11); for c=1000,d=10988,x=2000 it is 182 vs U(2000)=181.
    assert_eq!(2000u64 * 1000 / 10988, 182);
    assert_eq!(u_(2000), 181);
}

#[test]
fn zero_denominator_semantics_and_overflow_are_rejected_via_params() {
    // R so large that P*R overflows u64 -> every branch that computes I rejects.
    let leaf = leaf_hash();
    let tx = accept_tx(leaf);
    let r = base(ACCEPT).param("RATE_BPS", "18446744073709551615").tx(tx).run();
    assert!(r.is_err());
}
