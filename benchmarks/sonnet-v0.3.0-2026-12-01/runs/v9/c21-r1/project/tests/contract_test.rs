mod common;
use common::{compile, sha256, Input, Output, Spend, Tx};
use simplex::simplicityhl::simplicity::bitcoin::secp256k1;
use simplex::simplicityhl::{Arguments, Value, WitnessNameToValueMap};
use std::collections::HashMap;

const SOURCE: &str = include_str!("../simf/contract.simf");

const CA: [u8; 32] = [0x11; 32];
const PA: [u8; 32] = [0x22; 32];
const BN: [u8; 32] = [0x33; 32];
const LN: [u8; 32] = [0x44; 32];
const OTHER: [u8; 32] = [0x55; 32];
const C: u64 = 1000;
const P: u64 = 10000;
const R: u64 = 500; // I = 500, T = 10500, Q(I) = 50
const T: u64 = 10500;
const E: u32 = 1000;
const INTERNAL: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

fn ph() -> Vec<u8> { vec![0x61] }
fn la() -> Vec<u8> { vec![0x62] }
fn lf() -> Vec<u8> { vec![0x63] }
fn fa() -> Vec<u8> { vec![0x64] }
fn ff() -> Vec<u8> { vec![0x65] }
fn burn() -> Vec<u8> { vec![0x6a] }
fn any() -> Vec<u8> { vec![0x51] }

fn hex32(b: &[u8; 32]) -> String { format!("0x{}", hex::encode(b)) }

fn params_with(r: u64, c: u64) -> Vec<(&'static str, String)> {
    vec![
        ("CA", hex32(&CA)),
        ("C", c.to_string()),
        ("PA", hex32(&PA)),
        ("P", P.to_string()),
        ("R", r.to_string()),
        ("E", E.to_string()),
        ("BN", hex32(&BN)),
        ("LN", hex32(&LN)),
        ("PH", hex32(&sha256(&ph()))),
        ("LA", hex32(&sha256(&la()))),
        ("LF", hex32(&sha256(&lf()))),
        ("FA", hex32(&sha256(&fa()))),
        ("FF", hex32(&sha256(&ff()))),
    ]
}
fn params() -> Vec<(&'static str, String)> { params_with(R, C) }

fn cmr_of(source: &str, params: &[(&'static str, String)]) -> [u8; 32] {
    let template = compile(source).unwrap();
    let map: HashMap<&str, &String> = params.iter().map(|(k, v)| (*k, v)).collect();
    let mut args = HashMap::new();
    for (name, ty) in template.parameters().iter() {
        let v = Value::parse_from_str(map[name.as_str()], ty).unwrap();
        args.insert(name.clone(), v);
    }
    let program = template.instantiate(Arguments::from_map(args), false).unwrap();
    program.commit().cmr().to_byte_array()
}

fn tagged(tag: &str, msg: &[u8]) -> [u8; 32] {
    let t = sha256(tag.as_bytes());
    sha256(&[&t[..], &t[..], msg].concat())
}

/// Independent computation of the state scriptPubKey for this program's CMR.
fn state_script(cmr: &[u8; 32], active: bool, debt: u64) -> Vec<u8> {
    let leaf = tagged("TapLeaf/elements", &[&[0xbe, 32][..], &cmr[..]].concat());
    let mut a = [0u8; 32];
    a[31] = active as u8;
    let mut d = [0u8; 32];
    d[24..].copy_from_slice(&debt.to_be_bytes());
    let branch = |x: [u8; 32], y: [u8; 32]| {
        let (l, r) = if x <= y { (x, y) } else { (y, x) };
        tagged("TapBranch/elements", &[l, r].concat())
    };
    let root = branch(branch(leaf, tagged("TapData", &a)), tagged("TapData", &d));
    let internal = hex::decode(INTERNAL).unwrap();
    let tweak = tagged("TapTweak/elements", &[&internal[..], &root[..]].concat());
    let secp = secp256k1::Secp256k1::new();
    let key = secp256k1::XOnlyPublicKey::from_slice(&internal).unwrap();
    let (tweaked, _) = key.add_tweak(&secp, &secp256k1::Scalar::from_be_bytes(tweak).unwrap()).unwrap();
    [vec![0x51, 0x20], tweaked.serialize().to_vec()].concat()
}

struct Loan {
    cmr: [u8; 32],
    params: Vec<(&'static str, String)>,
}
impl Loan {
    fn new() -> Self { Self::with(params()) }
    fn with(params: Vec<(&'static str, String)>) -> Self {
        Loan { cmr: cmr_of(SOURCE, &params), params }
    }
    fn s(&self, active: bool, debt: u64) -> Vec<u8> { state_script(&self.cmr, active, debt) }
    fn spend(&self, selector: &str, tx: Tx) -> Spend<'static> {
        let mut s = Spend::new(SOURCE);
        for (k, v) in &self.params {
            s = s.param(k, v);
        }
        s.witness("SELECTOR", selector).tx(tx)
    }
}

fn inp(n: u8, asset: [u8; 32], amount: u64, script: Vec<u8>) -> Input {
    Input { txid: [n; 32], asset, amount, script, ..Default::default() }
}
fn out(asset: [u8; 32], amount: u64, script: Vec<u8>) -> Output { Output { asset, amount, script } }
fn tx(inputs: Vec<Input>, outputs: Vec<Output>, index: usize) -> Tx {
    Tx { inputs, outputs, index, ..Default::default() }
}

// ---------------------------------------------------------------- acceptance

const ACCEPT: &str = "Left(Left(()))";

fn accept_tx(l: &Loan) -> Tx {
    tx(
        vec![inp(1, CA, C, l.s(false, T)), inp(2, LN, 1, any()), inp(3, PA, 20000, any())],
        vec![out(CA, C, l.s(true, T)), out(PA, P, ph()), out(LN, 1, any()), Output::fee(500)],
        0,
    )
}

#[test]
fn acceptance_accepts() {
    let l = Loan::new();
    l.spend(ACCEPT, accept_tx(&l)).accepts();
    // Lender NFT scripts are unconstrained; extra inputs/outputs allowed.
    let mut t = accept_tx(&l);
    t.inputs[1].script = vec![0x53];
    t.outputs[2].script = vec![0x54];
    t.outputs.push(out(OTHER, 5, any()));
    l.spend(ACCEPT, t).accepts();
}

#[test]
fn acceptance_rejects_each_violation() {
    let l = Loan::new();
    let cases: Vec<fn(&Loan, &mut Tx)> = vec![
        |_, t| t.index = 1,
        |_, t| t.inputs[0].asset = OTHER,
        |_, t| t.inputs[0].amount = C - 1,
        |l, t| t.inputs[0].script = l.s(true, T),
        |l, t| t.inputs[0].script = l.s(false, T - 1),
        |_, t| t.outputs[0].asset = OTHER,
        |_, t| t.outputs[0].amount = C + 1,
        |l, t| t.outputs[0].script = l.s(false, T),
        |l, t| t.outputs[0].script = l.s(true, T - 1),
        |_, t| t.inputs[1].asset = OTHER,
        |_, t| t.inputs[1].amount = 2,
        |_, t| t.outputs[2].asset = OTHER,
        |_, t| t.outputs[2].amount = 2,
        |_, t| t.outputs[1].asset = OTHER,
        |_, t| t.outputs[1].amount = P - 1,
        |_, t| t.outputs[1].script = la(),
        |_, t| { t.outputs.truncate(2); },
    ];
    for (i, f) in cases.iter().enumerate() {
        let mut t = accept_tx(&l);
        f(&l, &mut t);
        println!("acceptance rejection case {i}");
        l.spend(ACCEPT, t).rejects();
    }
}

// ---------------------------------------------------------------- cancellation

const CANCEL: &str = "Left(Right(()))";

fn cancel_tx(l: &Loan) -> Tx {
    tx(
        vec![inp(1, CA, C, l.s(false, T)), inp(2, LN, 1, any()), inp(3, BN, 1, any())],
        vec![out(LN, 1, burn()), out(BN, 1, vec![0x6a, 0x01, 0xff]), out(CA, C, any())],
        0,
    )
}

#[test]
fn cancellation_accepts() {
    let l = Loan::new();
    l.spend(CANCEL, cancel_tx(&l)).accepts();
}

#[test]
fn cancellation_rejects_each_violation() {
    let l = Loan::new();
    let cases: Vec<fn(&Loan, &mut Tx)> = vec![
        |_, t| t.index = 1,
        |_, t| t.inputs[0].asset = OTHER,
        |_, t| t.inputs[0].amount = C + 1,
        |l, t| t.inputs[0].script = l.s(true, T),
        |_, t| t.inputs[1].asset = OTHER,
        |_, t| t.inputs[1].amount = 2,
        |_, t| t.outputs[0].script = any(),
        |_, t| t.outputs[0].asset = BN,
        |_, t| t.outputs[0].amount = 0,
        |_, t| t.inputs[2].asset = OTHER,
        |_, t| t.inputs[2].amount = 2,
        |_, t| t.outputs[1].script = any(),
        |_, t| t.outputs[1].asset = LN,
        |_, t| t.outputs[1].amount = 2,
    ];
    for (i, f) in cases.iter().enumerate() {
        let mut t = cancel_tx(&l);
        f(&l, &mut t);
        println!("cancellation rejection case {i}");
        l.spend(CANCEL, t).rejects();
    }
}

// ---------------------------------------------------------------- partial repayment

fn partial(d: u64, x: u64) -> String { format!("Right(Left(Left(({d}, {x}))))") }

// First installment (paid == 0): d=T, x=200 -> U=19, protocol 20 at FA, lender 180 at LA.
fn partial_first(l: &Loan) -> Tx {
    tx(
        vec![inp(1, BN, 1, any()), inp(2, CA, C, l.s(true, T)), inp(3, PA, 300, any())],
        vec![out(BN, 1, any()), out(CA, 981, l.s(true, 10300)), out(PA, 180, la()), out(PA, 20, fa())],
        1,
    )
}

// Second installment (paid=200 > 0, protocol_paid=20 < 50): x=400 -> U=38,
// fee_this=300 -> protocol 30 (total 50 -> FF), lender 370.
fn partial_second(l: &Loan) -> Tx {
    tx(
        vec![inp(1, BN, 1, any()), inp(2, CA, 981, l.s(true, 10300)), inp(3, PA, 180, la()), inp(4, PA, 20, fa())],
        vec![out(BN, 1, any()), out(CA, 943, l.s(true, 9900)), out(PA, 550, la()), out(PA, 50, ff())],
        1,
    )
}

// Third installment (protocol_paid=50 >= Q(I)): no fee vault checks. x=900 -> U=85.
fn partial_third(l: &Loan) -> Tx {
    tx(
        vec![inp(1, BN, 1, any()), inp(2, CA, 943, l.s(true, 9900)), inp(3, PA, 550, la())],
        vec![out(BN, 1, any()), out(CA, 858, l.s(true, 9000)), out(PA, 1450, la())],
        1,
    )
}

#[test]
fn partial_repayment_accepts() {
    let l = Loan::new();
    l.spend(&partial(T, 200), partial_first(&l)).accepts();
    l.spend(&partial(10300, 400), partial_second(&l)).accepts();
    l.spend(&partial(9900, 900), partial_third(&l)).accepts();
    // Finalized fee vault is neither required nor checked when present with any value.
    let mut t = partial_third(&l);
    t.inputs.push(inp(5, PA, 50, ff()));
    t.outputs.push(out(OTHER, 1, any()));
    l.spend(&partial(9900, 900), t).accepts();
    // Fee fully paid on the first installment -> FF; x=1050, U=100, protocol 50, lender 1000.
    let t = tx(
        vec![inp(1, BN, 1, any()), inp(2, CA, C, l.s(true, T))],
        vec![out(BN, 1, any()), out(CA, 900, l.s(true, 9450)), out(PA, 1000, la()), out(PA, 50, ff())],
        1,
    );
    l.spend(&partial(T, 1050), t).accepts();
    // Boundary x = d - 1.
    let t = tx(
        vec![inp(1, BN, 1, any()), inp(2, CA, 858, l.s(true, 9000)), inp(3, PA, 1450, la())],
        vec![out(BN, 1, any()), out(CA, 858 - 857, l.s(true, 1)), out(PA, 1450 + 8999, la())],
        1,
    );
    l.spend(&partial(9000, 8999), t).accepts();
}

#[test]
fn partial_repayment_rejects_each_violation() {
    let l = Loan::new();
    let first: Vec<fn(&Loan, &mut Tx)> = vec![
        |_, t| t.index = 0,
        |_, t| t.inputs[1].asset = OTHER,
        |_, t| t.inputs[1].amount = 982,
        |l, t| t.inputs[1].script = l.s(false, T),
        |_, t| t.outputs[1].asset = OTHER,
        |_, t| t.outputs[1].amount = 982,
        |_, t| t.outputs[1].amount = 980,
        |l, t| t.outputs[1].script = l.s(true, 10299),
        |l, t| t.outputs[1].script = l.s(false, 10300),
        |_, t| t.inputs[0].asset = OTHER,
        |_, t| t.inputs[0].amount = 2,
        |_, t| t.outputs[0].asset = OTHER,
        |_, t| t.outputs[0].amount = 2,
        |_, t| t.outputs[2].amount = 181,
        |_, t| t.outputs[2].asset = OTHER,
        |_, t| t.outputs[2].script = lf(),
        |_, t| t.outputs[3].amount = 19,
        |_, t| t.outputs[3].script = ff(),
        |_, t| t.outputs[3].asset = OTHER,
        |_, t| { t.outputs.truncate(3); },
    ];
    for (i, f) in first.iter().enumerate() {
        let mut t = partial_first(&l);
        f(&l, &mut t);
        println!("partial(first) rejection case {i}");
        l.spend(&partial(T, 200), t).rejects();
    }
    let second: Vec<fn(&Loan, &mut Tx)> = vec![
        |_, t| t.inputs[2].script = lf(),
        |_, t| t.inputs[2].asset = OTHER,
        |_, t| t.outputs[2].amount = 549,
        |_, t| t.inputs[3].script = ff(),
        |_, t| t.inputs[3].asset = OTHER,
        |_, t| t.outputs[3].amount = 49,
        |_, t| t.outputs[3].script = fa(),
        |_, t| { t.inputs.truncate(3); },
    ];
    for (i, f) in second.iter().enumerate() {
        let mut t = partial_second(&l);
        f(&l, &mut t);
        println!("partial(second) rejection case {i}");
        l.spend(&partial(10300, 400), t).rejects();
    }
    // Witness debt not matching the state script.
    l.spend(&partial(10301, 400), partial_second(&l)).rejects();
    // x = 0 and x = d are not partial repayments.
    let t = tx(
        vec![inp(1, BN, 1, any()), inp(2, CA, C, l.s(true, T))],
        vec![out(BN, 1, any()), out(CA, C, l.s(true, T)), out(PA, 0, la()), out(PA, 0, fa())],
        1,
    );
    l.spend(&partial(T, 0), t).rejects();
    let t = tx(
        vec![inp(1, BN, 1, any()), inp(2, CA, 858, l.s(true, 9000)), inp(3, PA, 1450, la())],
        vec![out(BN, 1, any()), out(CA, 0, l.s(true, 0)), out(PA, 10450, lf())],
        1,
    );
    l.spend(&partial(9000, 9000), t).rejects();
}

/// Floors do not compose: locally valid installments can leave collateral that the next
/// cumulative validation rejects. This is the specified behavior, not repaired.
#[test]
fn installment_rounding_drift_is_preserved() {
    let l = Loan::new();
    // U(10) = 0, so no collateral is released on each of two installments.
    let t1 = tx(
        vec![inp(1, BN, 1, any()), inp(2, CA, C, l.s(true, T))],
        vec![out(BN, 1, any()), out(CA, C, l.s(true, 10490)), out(PA, 9, la()), out(PA, 1, fa())],
        1,
    );
    l.spend(&partial(T, 10), t1).accepts();
    let t2 = tx(
        vec![inp(1, BN, 1, any()), inp(2, CA, C, l.s(true, 10490)), inp(3, PA, 9, la()), inp(4, PA, 1, fa())],
        vec![out(BN, 1, any()), out(CA, C, l.s(true, 10480)), out(PA, 18, la()), out(PA, 2, fa())],
        1,
    );
    l.spend(&partial(10490, 10), t2).accepts();
    // Now U(T-d)=U(20)=1, so c=1000 fails validation; c=999 would be required.
    let liq = |c: u64| {
        Tx {
            locktime: E,
            ..tx(vec![inp(1, CA, c, l.s(true, 10480)), inp(2, LN, 1, any())], vec![out(LN, 1, burn())], 0)
        }
    };
    l.spend("Right(Right(10480))", liq(C)).rejects();
    l.spend("Right(Right(10480))", liq(999)).accepts();
}

// ---------------------------------------------------------------- full repayment

fn full(d: u64) -> String { format!("Right(Left(Right({d})))") }

#[test]
fn full_repayment_accepts() {
    let l = Loan::new();
    // paid == 0: vault outputs created without inspecting vault inputs.
    let t = tx(
        vec![inp(1, BN, 1, any()), inp(2, CA, C, l.s(true, T))],
        vec![out(BN, 1, burn()), out(PA, 10450, lf()), out(PA, 50, ff())],
        1,
    );
    l.spend(&full(T), t).accepts();
    // paid > 0, protocol_paid < Q(I): both vault inputs consumed.
    let t = tx(
        vec![inp(1, BN, 1, any()), inp(2, CA, 981, l.s(true, 10300)), inp(3, PA, 180, la()), inp(4, PA, 20, fa())],
        vec![out(BN, 1, burn()), out(PA, 180 + 10270, lf()), out(PA, 50, ff())],
        1,
    );
    l.spend(&full(10300), t).accepts();
    // protocol_paid >= Q(I): no fee vault checks; lender successor LF. After expiration too.
    let t = Tx {
        locktime: E + 100,
        ..tx(
            vec![inp(1, BN, 1, any()), inp(2, CA, 858, l.s(true, 9000)), inp(3, PA, 1450, la())],
            vec![out(BN, 1, burn()), out(PA, 10450, lf())],
            1,
        )
    };
    l.spend(&full(9000), t).accepts();
}

fn full_base(l: &Loan) -> Tx {
    tx(
        vec![inp(1, BN, 1, any()), inp(2, CA, 981, l.s(true, 10300)), inp(3, PA, 180, la()), inp(4, PA, 20, fa())],
        vec![out(BN, 1, burn()), out(PA, 10450, lf()), out(PA, 50, ff())],
        1,
    )
}

#[test]
fn full_repayment_rejects_each_violation() {
    let l = Loan::new();
    let cases: Vec<fn(&Loan, &mut Tx)> = vec![
        |_, t| t.index = 0,
        |_, t| t.inputs[1].amount = 980,
        |_, t| t.inputs[1].asset = OTHER,
        |l, t| t.inputs[1].script = l.s(false, 10300),
        |_, t| t.inputs[0].asset = OTHER,
        |_, t| t.inputs[0].amount = 2,
        |_, t| t.outputs[0].script = any(),
        |_, t| t.outputs[0].asset = OTHER,
        |_, t| t.outputs[0].amount = 2,
        |_, t| t.outputs[1].script = la(),
        |_, t| t.outputs[1].amount = 10449,
        |_, t| t.inputs[2].script = lf(),
        |_, t| t.outputs[2].script = fa(),
        |_, t| t.outputs[2].amount = 51,
        |_, t| t.inputs[3].script = ff(),
    ];
    for (i, f) in cases.iter().enumerate() {
        let mut t = full_base(&l);
        f(&l, &mut t);
        println!("full rejection case {i}");
        l.spend(&full(10300), t).rejects();
    }
    l.spend(&full(10299), full_base(&l)).rejects();
}

// ---------------------------------------------------------------- liquidation

const LIQ: &str = "Right(Right(10500))";

fn liq_tx(l: &Loan, locktime: u32) -> Tx {
    Tx {
        locktime,
        ..tx(vec![inp(1, CA, C, l.s(true, T)), inp(2, LN, 1, any())], vec![out(LN, 1, burn()), out(CA, C, any())], 0)
    }
}

#[test]
fn liquidation_accepts_at_and_after_expiration() {
    let l = Loan::new();
    l.spend(LIQ, liq_tx(&l, E)).accepts();
    l.spend(LIQ, liq_tx(&l, E + 1)).accepts();
    // Partially repaid loan: d=9900 with c=943.
    let t = Tx {
        locktime: E,
        ..tx(vec![inp(1, CA, 943, l.s(true, 9900)), inp(2, LN, 1, any())], vec![out(LN, 1, burn())], 0)
    };
    l.spend("Right(Right(9900))", t).accepts();
}

#[test]
fn liquidation_rejects_each_violation() {
    let l = Loan::new();
    l.spend(LIQ, liq_tx(&l, E - 1)).rejects();
    // Final sequence disables lock time.
    let mut t = liq_tx(&l, E);
    for i in t.inputs.iter_mut() { i.sequence = 0xffff_ffff; }
    l.spend(LIQ, t).rejects();
    // Time-based lock is not a height.
    l.spend(LIQ, liq_tx(&l, 500_000_001)).rejects();
    let cases: Vec<fn(&Loan, &mut Tx)> = vec![
        |_, t| t.index = 1,
        |_, t| t.inputs[0].amount = C - 1,
        |_, t| t.inputs[0].asset = OTHER,
        |l, t| t.inputs[0].script = l.s(false, T),
        |_, t| t.inputs[1].asset = OTHER,
        |_, t| t.inputs[1].amount = 2,
        |_, t| t.outputs[0].script = any(),
        |_, t| t.outputs[0].amount = 2,
        |_, t| t.outputs[0].asset = BN,
    ];
    for (i, f) in cases.iter().enumerate() {
        let mut t = liq_tx(&l, E);
        f(&l, &mut t);
        println!("liquidation rejection case {i}");
        l.spend(LIQ, t).rejects();
    }
    l.spend("Right(Right(10499))", liq_tx(&l, E)).rejects();
}

// ---------------------------------------------------------------- arithmetic helpers

fn helper(body: &str) -> Spend<'static> {
    let src = format!("use crate::lib::math::m;\nfn main() {{ {body} }}");
    let mut s = Spend::new(&src);
    for (k, v) in params() {
        s = s.param(k, &v);
    }
    s
}

#[test]
fn m_semantics() {
    helper("assert!(jet::eq_64(m(7, 3, 2), 10));").accepts();
    // Zero denominator succeeds with zero.
    helper("assert!(jet::eq_64(m(7, 3, 0), 0));").accepts();
    // Product must fit u64 even when the quotient would.
    helper("let _: u64 = m(9223372036854775808, 2, 4);").rejects();
    helper("assert!(jet::eq_64(m(9223372036854775807, 2, 2), 9223372036854775807));").accepts();
}

#[test]
fn interest_product_overflow_rejects() {
    // P*R overflow at deployment makes every branch reject (I is computed in every branch).
    let l = Loan::with(params_with(u64::MAX, C));
    l.spend(ACCEPT, accept_tx(&l)).rejects();
}
