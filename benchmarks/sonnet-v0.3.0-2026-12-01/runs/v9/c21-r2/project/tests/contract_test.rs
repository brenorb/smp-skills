mod common;
use common::{sha256, Input, Output, Spend, Tx};
use simplex::simplicityhl::simplicity::bitcoin::secp256k1;
use std::cell::RefCell;

const SOURCE: &str = include_str!("../simf/contract.simf");
const STATE_KEY: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

const CA: [u8; 32] = [0x11; 32];
const PA: [u8; 32] = [0x22; 32];
const BN: [u8; 32] = [0x33; 32];
const LN: [u8; 32] = [0x44; 32];
const OTHER: [u8; 32] = [0x55; 32];

fn script(tag: u8) -> Vec<u8> {
    vec![0xa0, tag]
}
fn ph() -> Vec<u8> { script(1) }
fn la() -> Vec<u8> { script(2) }
fn lf() -> Vec<u8> { script(3) }
fn fa() -> Vec<u8> { script(4) }
fn ff() -> Vec<u8> { script(5) }
fn any() -> Vec<u8> { script(9) }
fn burn() -> Vec<u8> { vec![0x6a] }
fn burn_data() -> Vec<u8> { vec![0x6a, 0x01, 0x07] }

fn hx(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(bytes))
}

#[derive(Clone, Copy)]
struct Loan { c: u64, p: u64, r: u64, e: u32 }
const LOAN: Loan = Loan { c: 1000, p: 10_000, r: 500, e: 100 }; // I = 500, T = 10500, Q(I) = 50

fn base(l: Loan) -> Spend<'static> {
    Spend::new(SOURCE)
        .param("CA", &hx(&CA))
        .param("C", &l.c.to_string())
        .param("PA", &hx(&PA))
        .param("P", &l.p.to_string())
        .param("R", &l.r.to_string())
        .param("E", &l.e.to_string())
        .param("BN", &hx(&BN))
        .param("LN", &hx(&LN))
        .param("PH", &hx(&sha256(&ph())))
        .param("LA", &hx(&sha256(&la())))
        .param("LF", &hx(&sha256(&lf())))
        .param("FA", &hx(&sha256(&fa())))
        .param("FF", &hx(&sha256(&ff())))
}

// ---- Independent computation of S(a, d) ----

fn tagged(tag: &str, data: &[u8]) -> [u8; 32] {
    let t = sha256(tag.as_bytes());
    sha256(&[&t[..], &t[..], data].concat())
}

fn leaf_hash(l: Loan) -> [u8; 32] {
    let cell: RefCell<Option<(Vec<u8>, Vec<u8>)>> = RefCell::new(None);
    let _ = Spend::new(SOURCE)
        .param("CA", &hx(&CA))
        .param("C", &l.c.to_string())
        .param("PA", &hx(&PA))
        .param("P", &l.p.to_string())
        .param("R", &l.r.to_string())
        .param("E", &l.e.to_string())
        .param("BN", &hx(&BN))
        .param("LN", &hx(&LN))
        .param("PH", &hx(&sha256(&ph())))
        .param("LA", &hx(&sha256(&la())))
        .param("LF", &hx(&sha256(&lf())))
        .param("FA", &hx(&sha256(&fa())))
        .param("FF", &hx(&sha256(&ff())))
        .witness("ACTION", "Left(Left(()))")
        .message(|env| {
            *cell.borrow_mut() = Some((env.jet("tapleaf_hash"), env.jet("script_cmr")));
            [0; 32]
        })
        .run();
    let (leaf, cmr) = cell.into_inner().unwrap();
    // Sanity: the environment's leaf is the Elements Simplicity leaf of this program's CMR.
    let expected = tagged("TapLeaf/elements", &[&[0xbe, 0x20][..], &cmr[..]].concat());
    assert_eq!(leaf, expected.to_vec());
    leaf.try_into().unwrap()
}

fn branch(a: [u8; 32], b: [u8; 32]) -> [u8; 32] {
    let (x, y) = if a <= b { (a, b) } else { (b, a) };
    tagged("TapBranch/elements", &[x, y].concat())
}

fn data_leaf(v: u64) -> [u8; 32] {
    let mut bytes = [0u8; 32];
    bytes[24..].copy_from_slice(&v.to_be_bytes());
    tagged("TapData", &bytes)
}

/// Full scriptPubKey bytes of S(a, d).
fn state(l: Loan, a: bool, d: u64) -> Vec<u8> {
    let root = branch(branch(leaf_hash(l), data_leaf(a as u64)), data_leaf(d));
    let key_bytes = hex::decode(STATE_KEY).unwrap();
    let tweak = tagged("TapTweak/elements", &[&key_bytes[..], &root[..]].concat());
    let secp = secp256k1::Secp256k1::new();
    let key = secp256k1::XOnlyPublicKey::from_slice(&key_bytes).unwrap();
    let (tweaked, _) = key.add_tweak(&secp, &secp256k1::Scalar::from_be_bytes(tweak).unwrap()).unwrap();
    [&[0x51, 0x20][..], &tweaked.serialize()[..]].concat()
}

// ---- Transaction builders ----

fn inp(asset: [u8; 32], amount: u64, script: Vec<u8>) -> Input {
    Input { asset, amount, script, ..Default::default() }
}
fn out(asset: [u8; 32], amount: u64, script: Vec<u8>) -> Output {
    Output { asset, amount, script }
}
fn tx(index: usize, inputs: Vec<Input>, outputs: Vec<Output>) -> Tx {
    let inputs = inputs.into_iter().enumerate().map(|(i, x)| Input { vout: i as u32, ..x }).collect();
    Tx { index, inputs, outputs, ..Default::default() }
}

const ACCEPT: &str = "Left(Left(()))";
const CANCEL: &str = "Left(Right(()))";
fn partial(d: u64, x: u64) -> String { format!("Right(Left(Left(({d}, {x}))))") }
fn full(d: u64) -> String { format!("Right(Left(Right({d})))") }
fn liquidate(d: u64) -> String { format!("Right(Right({d}))") }

// ---- Helpers ----

#[test]
fn m_semantics() {
    let s = |body: &str| {
        Spend::new(&format!("use crate::lib::math::m; fn main() {{ {body} }}"))
            .param("P", "1").param("R", "1").param("C", "1")
    };
    let ok = |body: &str| s(body).accepts();
    let bad = |body: &str| s(body).rejects();
    ok("assert!(jet::eq_64(m(10500, 1000, 10000), 1050));");
    ok("assert!(jet::eq_64(m(7, 3, 2), 10));");
    // denominator zero returns zero, does not reject
    ok("assert!(jet::eq_64(m(7, 3, 0), 0));");
    // product must fit in u64 even when the quotient would
    bad("let _: u64 = m(18446744073709551615, 2, 4);");
    ok("assert!(jet::eq_64(m(18446744073709551615, 1, 1), 18446744073709551615));");
}

// ---- Acceptance ----

fn accept_tx(l: Loan) -> (Vec<Input>, Vec<Output>) {
    let t = 10_500;
    let t = if l.p == LOAN.p && l.r == LOAN.r { t } else { l.p + l.p * l.r / 10_000 };
    (
        vec![inp(CA, l.c, state(l, false, t)), inp(LN, 1, any())],
        vec![out(CA, l.c, state(l, true, t)), out(PA, l.p, ph()), out(LN, 1, any()), Output::fee(500)],
    )
}

#[test]
fn acceptance_accepts() {
    let (i, o) = accept_tx(LOAN);
    base(LOAN).witness("ACTION", ACCEPT).tx(tx(0, i.clone(), o.clone())).accepts();
    // LN scripts unconstrained, extra inputs/outputs allowed, no expiry check
    let mut i2 = i.clone();
    i2[1].script = la();
    i2.push(inp(OTHER, 5, any()));
    let mut o2 = o.clone();
    o2[2].script = burn_data();
    o2.push(out(OTHER, 5, any()));
    base(LOAN).witness("ACTION", ACCEPT).tx(Tx { locktime: 1_000_000, ..tx(0, i2, o2) }).accepts();
}

#[test]
fn acceptance_rejects() {
    let (i, o) = accept_tx(LOAN);
    let run = |i: Vec<Input>, o: Vec<Output>, idx: usize| base(LOAN).witness("ACTION", ACCEPT).tx(tx(idx, i, o)).rejects();
    run(i.clone(), o.clone(), 1); // wrong current index
    let mut x = i.clone(); x[0].script = state(LOAN, true, 10_500); run(x, o.clone(), 0);
    let mut x = i.clone(); x[0].script = state(LOAN, false, 10_499); run(x, o.clone(), 0);
    let mut x = i.clone(); x[0].amount = 999; run(x, o.clone(), 0);
    let mut x = i.clone(); x[0].asset = OTHER; run(x, o.clone(), 0);
    let mut x = i.clone(); x[1].asset = OTHER; run(x, o.clone(), 0);
    let mut x = i.clone(); x[1].amount = 2; run(x, o.clone(), 0);
    let mut x = o.clone(); x[0].script = state(LOAN, false, 10_500); run(i.clone(), x, 0);
    let mut x = o.clone(); x[0].amount = 999; run(i.clone(), x, 0);
    let mut x = o.clone(); x[1].amount = 9_999; run(i.clone(), x, 0);
    let mut x = o.clone(); x[1].asset = OTHER; run(i.clone(), x, 0);
    let mut x = o.clone(); x[1].script = any(); run(i.clone(), x, 0);
    let mut x = o.clone(); x[2].asset = OTHER; run(i.clone(), x, 0);
    let mut x = o.clone(); x[2].amount = 2; run(i.clone(), x, 0);
    run(i.clone(), o[..2].to_vec(), 0); // missing LN output
    run(i[..1].to_vec(), o.clone(), 0); // missing LN input
}

#[test]
fn interest_product_overflow_rejects() {
    let l = Loan { c: 1000, p: u64::MAX / 2, r: 3, e: 100 };
    let i = vec![inp(CA, l.c, any()), inp(LN, 1, any())];
    let o = vec![out(CA, l.c, any()), out(PA, l.p, ph()), out(LN, 1, any())];
    base(l).witness("ACTION", ACCEPT).tx(tx(0, i, o)).rejects();
}

#[test]
fn zero_total_debt_divides_to_zero() {
    // P = 0 makes T = 0; U(x) = M(x, C, 0) = 0 does not reject.
    let l = Loan { c: 1000, p: 0, r: 500, e: 100 };
    let (i, o) = accept_tx(l);
    base(l).witness("ACTION", ACCEPT).tx(tx(0, i, o)).accepts();
    let i = vec![inp(CA, 1000, state(l, true, 0)), inp(LN, 1, any())];
    let o = vec![out(LN, 1, burn())];
    base(l).witness("ACTION", &liquidate(0)).tx(Tx { locktime: 100, ..tx(0, i, o) }).accepts();
}

// ---- Cancellation ----

fn cancel_tx() -> (Vec<Input>, Vec<Output>) {
    (
        vec![inp(CA, 1000, state(LOAN, false, 10_500)), inp(LN, 1, any()), inp(BN, 1, any())],
        vec![out(LN, 1, burn()), out(BN, 1, burn_data()), out(CA, 1000, any())],
    )
}

#[test]
fn cancellation_accepts() {
    let (i, o) = cancel_tx();
    base(LOAN).witness("ACTION", CANCEL).tx(tx(0, i.clone(), o.clone())).accepts();
    // collateral destination unconstrained
    base(LOAN).witness("ACTION", CANCEL).tx(tx(0, i, o[..2].to_vec())).accepts();
}

#[test]
fn cancellation_rejects() {
    let (i, o) = cancel_tx();
    let run = |i: Vec<Input>, o: Vec<Output>, idx: usize| base(LOAN).witness("ACTION", CANCEL).tx(tx(idx, i, o)).rejects();
    run(i.clone(), o.clone(), 1);
    let mut x = i.clone(); x[0].script = state(LOAN, true, 10_500); run(x, o.clone(), 0);
    let mut x = i.clone(); x[0].amount = 1001; run(x, o.clone(), 0);
    let mut x = i.clone(); x[1].asset = BN; run(x, o.clone(), 0);
    let mut x = i.clone(); x[2].amount = 2; run(x, o.clone(), 0);
    let mut x = o.clone(); x[0].script = any(); run(i.clone(), x, 0); // LN not burned
    let mut x = o.clone(); x[1].script = any(); run(i.clone(), x, 0); // BN not burned
    let mut x = o.clone(); x[0].asset = OTHER; run(i.clone(), x, 0);
    let mut x = o.clone(); x[1].amount = 2; run(i.clone(), x, 0);
    run(i[..2].to_vec(), o.clone(), 0);
}

// ---- Partial repayment ----

// First installment from d = T (paid = 0): x = 1000, U(1000) = 95, protocol 50 -> FF, lender 950 -> LA.
fn partial_first() -> (Vec<Input>, Vec<Output>) {
    (
        vec![inp(BN, 1, any()), inp(CA, 1000, state(LOAN, true, 10_500))],
        vec![
            out(BN, 1, any()),
            out(CA, 905, state(LOAN, true, 9_500)),
            out(PA, 950, la()),
            out(PA, 50, ff()),
        ],
    )
}

#[test]
fn partial_first_installment_accepts() {
    let (i, o) = partial_first();
    base(LOAN).witness("ACTION", &partial(10_500, 1000)).tx(tx(1, i.clone(), o.clone())).accepts();
    // vault inputs are not inspected when paid == 0
    let mut i2 = i.clone();
    i2.push(inp(OTHER, 1, any()));
    i2.push(inp(OTHER, 1, any()));
    base(LOAN).witness("ACTION", &partial(10_500, 1000)).tx(Tx { locktime: 1_000_000, ..tx(1, i2, o) }).accepts();
}

#[test]
fn partial_zero_valued_protocol_output_still_required() {
    // x = 5: protocol_this = Q(5) = 0, still an output PA/0 at FA; U(5) = 0.
    let i = vec![inp(BN, 1, any()), inp(CA, 1000, state(LOAN, true, 10_500))];
    let o = vec![out(BN, 1, any()), out(CA, 1000, state(LOAN, true, 10_495)), out(PA, 5, la()), out(PA, 0, fa())];
    base(LOAN).witness("ACTION", &partial(10_500, 5)).tx(tx(1, i.clone(), o.clone())).accepts();
    base(LOAN).witness("ACTION", &partial(10_500, 5)).tx(tx(1, i, o[..3].to_vec())).rejects();
}

#[test]
fn partial_first_installment_rejects() {
    let (i, o) = partial_first();
    let w = partial(10_500, 1000);
    let run = |i: Vec<Input>, o: Vec<Output>, idx: usize| base(LOAN).witness("ACTION", &w).tx(tx(idx, i, o)).rejects();
    run(i.clone(), o.clone(), 0); // wrong current index
    let mut x = i.clone(); x[1].amount = 999; run(x, o.clone(), 1); // collateral validation
    let mut x = i.clone(); x[1].script = state(LOAN, false, 10_500); run(x, o.clone(), 1);
    let mut x = i.clone(); x[1].asset = OTHER; run(x, o.clone(), 1);
    let mut x = i.clone(); x[0].asset = OTHER; run(x, o.clone(), 1); // BN input
    let mut x = o.clone(); x[0].amount = 2; run(i.clone(), x, 1); // BN output
    let mut x = o.clone(); x[1].amount = 904; run(i.clone(), x, 1);
    let mut x = o.clone(); x[1].amount = 906; run(i.clone(), x, 1);
    let mut x = o.clone(); x[1].script = state(LOAN, true, 10_500); run(i.clone(), x, 1);
    let mut x = o.clone(); x[2].amount = 949; run(i.clone(), x, 1);
    let mut x = o.clone(); x[2].script = lf(); run(i.clone(), x, 1);
    let mut x = o.clone(); x[2].asset = OTHER; run(i.clone(), x, 1);
    let mut x = o.clone(); x[3].amount = 49; run(i.clone(), x, 1);
    let mut x = o.clone(); x[3].script = fa(); run(i.clone(), x, 1);
    // witness d mismatching the script
    base(LOAN).witness("ACTION", &partial(10_400, 1000)).tx(tx(1, i.clone(), o.clone())).rejects();
}

#[test]
fn partial_amount_bounds() {
    let i = vec![inp(BN, 1, any()), inp(CA, 1000, state(LOAN, true, 10_500))];
    // x = 0 rejects even with a consistent-looking successor
    let o0 = vec![out(BN, 1, any()), out(CA, 1000, state(LOAN, true, 10_500)), out(PA, 0, la()), out(PA, 0, fa())];
    base(LOAN).witness("ACTION", &partial(10_500, 0)).tx(tx(1, i.clone(), o0)).rejects();
    // x = d rejects
    let od = vec![out(BN, 1, any()), out(CA, 0, state(LOAN, true, 0)), out(PA, 10_450, lf()), out(PA, 50, ff())];
    base(LOAN).witness("ACTION", &partial(10_500, 10_500)).tx(tx(1, i.clone(), od)).rejects();
    // x = d - 1 accepts: U(10499) = 999, fee 50 -> FF, lender 10449 -> LA
    let o = vec![out(BN, 1, any()), out(CA, 1, state(LOAN, true, 1)), out(PA, 10_449, la()), out(PA, 50, ff())];
    base(LOAN).witness("ACTION", &partial(10_500, 10_499)).tx(tx(1, i, o)).accepts();
}

// Second installment after the first: d = 9500, c = 905, paid = 1000 >= I -> no protocol checks.
#[test]
fn partial_after_fee_fully_paid_skips_protocol_vault() {
    let i = vec![inp(BN, 1, any()), inp(CA, 905, state(LOAN, true, 9_500)), inp(PA, 950, la())];
    // U(500) = 47; lender 950 + 500 at LA
    let o = vec![out(BN, 1, any()), out(CA, 858, state(LOAN, true, 9_000)), out(PA, 1450, la())];
    let w = partial(9_500, 500);
    base(LOAN).witness("ACTION", &w).tx(tx(1, i.clone(), o.clone())).accepts();
    // a finalized protocol vault may be present but is not checked
    let mut i2 = i.clone(); i2.push(inp(PA, 50, ff()));
    let mut o2 = o.clone(); o2.push(out(OTHER, 1, any()));
    base(LOAN).witness("ACTION", &w).tx(tx(1, i2, o2)).accepts();
    // lender input must be PA at LA
    let mut x = i.clone(); x[2].script = lf(); base(LOAN).witness("ACTION", &w).tx(tx(1, x, o.clone())).rejects();
    let mut x = i.clone(); x[2].asset = OTHER; base(LOAN).witness("ACTION", &w).tx(tx(1, x, o.clone())).rejects();
    // lender input amount is not reconciled with cumulative entitlement
    let mut x = i.clone(); x[2].amount = 7;
    let mut y = o.clone(); y[2].amount = 507;
    base(LOAN).witness("ACTION", &w).tx(tx(1, x, y)).accepts();
    let mut y = o.clone(); y[2].amount = 1449;
    base(LOAN).witness("ACTION", &w).tx(tx(1, i.clone(), y)).rejects();
    // missing lender input
    base(LOAN).witness("ACTION", &w).tx(tx(1, i[..2].to_vec(), o.clone())).rejects();
}

// Small first installment leaves interest unpaid: x = 100 at T, then x = 300 at 10400.
#[test]
fn partial_with_active_protocol_vault() {
    let i1 = vec![inp(BN, 1, any()), inp(CA, 1000, state(LOAN, true, 10_500))];
    let o1 = vec![out(BN, 1, any()), out(CA, 991, state(LOAN, true, 10_400)), out(PA, 90, la()), out(PA, 10, fa())];
    base(LOAN).witness("ACTION", &partial(10_500, 100)).tx(tx(1, i1, o1)).accepts();

    // d = 10400, c = 991: paid = 100, protocol_paid = 10, protocol_this = 30 -> 40 at FA, lender 270.
    let i = vec![inp(BN, 1, any()), inp(CA, 991, state(LOAN, true, 10_400)), inp(PA, 90, la()), inp(PA, 10, fa())];
    let o = vec![out(BN, 1, any()), out(CA, 963, state(LOAN, true, 10_100)), out(PA, 360, la()), out(PA, 40, fa())];
    let w = partial(10_400, 300);
    base(LOAN).witness("ACTION", &w).tx(tx(1, i.clone(), o.clone())).accepts();
    let mut x = i.clone(); x[3].script = ff(); base(LOAN).witness("ACTION", &w).tx(tx(1, x, o.clone())).rejects();
    let mut x = o.clone(); x[3].amount = 39; base(LOAN).witness("ACTION", &w).tx(tx(1, i.clone(), x)).rejects();
    let mut x = o.clone(); x[3].script = ff(); base(LOAN).witness("ACTION", &w).tx(tx(1, i.clone(), x)).rejects();
    base(LOAN).witness("ACTION", &w).tx(tx(1, i[..3].to_vec(), o.clone())).rejects();
}

#[test]
fn installment_rounding_does_not_compose() {
    // After the 100 and 300 installments the chain holds c = 963 at d = 10100, but validation
    // requires c + U(10500 - 10100) = c + 38 == 1000, so the state produced above cannot be spent.
    let i = |c: u64| vec![inp(LN, 1, any()), inp(CA, c, state(LOAN, true, 10_100))];
    let i = |c: u64| { let mut v = i(c); v.swap(0, 1); v };
    let o = vec![out(LN, 1, burn())];
    let lt = |t: Tx| Tx { locktime: 100, ..t };
    base(LOAN).witness("ACTION", &liquidate(10_100)).tx(lt(tx(0, i(963), o.clone()))).rejects();
    base(LOAN).witness("ACTION", &liquidate(10_100)).tx(lt(tx(0, i(962), o))).accepts();
}

// ---- Full repayment ----

#[test]
fn full_repayment_from_start() {
    let i = vec![inp(BN, 1, any()), inp(CA, 1000, state(LOAN, true, 10_500))];
    let o = vec![out(BN, 1, burn()), out(PA, 10_450, lf()), out(PA, 50, ff())];
    let w = full(10_500);
    base(LOAN).witness("ACTION", &w).tx(tx(1, i.clone(), o.clone())).accepts();
    // after expiration as well
    base(LOAN).witness("ACTION", &w).tx(Tx { locktime: 1_000, ..tx(1, i.clone(), o.clone()) }).accepts();
    let run = |i: Vec<Input>, o: Vec<Output>, idx: usize| base(LOAN).witness("ACTION", &w).tx(tx(idx, i, o)).rejects();
    run(i.clone(), o.clone(), 0);
    let mut x = o.clone(); x[0].script = any(); run(i.clone(), x, 1); // BN not burned
    let mut x = i.clone(); x[0].asset = LN; run(x, o.clone(), 1);
    let mut x = o.clone(); x[1].script = la(); run(i.clone(), x, 1);
    let mut x = o.clone(); x[1].amount = 10_449; run(i.clone(), x, 1);
    let mut x = o.clone(); x[2].script = fa(); run(i.clone(), x, 1);
    let mut x = o.clone(); x[2].amount = 51; run(i.clone(), x, 1);
    let mut x = i.clone(); x[1].amount = 1001; run(x, o.clone(), 1);
    run(i.clone(), o[..2].to_vec(), 1);
}

#[test]
fn full_repayment_after_fee_paid() {
    // d = 9500, c = 905, lender vault 950 at LA; protocol_paid = Q(I): no protocol checks.
    let i = vec![inp(BN, 1, any()), inp(CA, 905, state(LOAN, true, 9_500)), inp(PA, 950, la())];
    let o = vec![out(BN, 1, burn_data()), out(PA, 10_450, lf())];
    let w = full(9_500);
    base(LOAN).witness("ACTION", &w).tx(tx(1, i.clone(), o.clone())).accepts();
    let mut x = i.clone(); x[2].script = lf(); base(LOAN).witness("ACTION", &w).tx(tx(1, x, o.clone())).rejects();
    let mut x = o.clone(); x[1].amount = 10_451; base(LOAN).witness("ACTION", &w).tx(tx(1, i.clone(), x)).rejects();
}

#[test]
fn full_repayment_with_active_protocol_vault() {
    // d = 10400, c = 991, lender 90 at LA, protocol 10 at FA -> lender 10450 at LF, protocol 50 at FF.
    let i = vec![inp(BN, 1, any()), inp(CA, 991, state(LOAN, true, 10_400)), inp(PA, 90, la()), inp(PA, 10, fa())];
    let o = vec![out(BN, 1, burn()), out(PA, 10_450, lf()), out(PA, 50, ff())];
    let w = full(10_400);
    base(LOAN).witness("ACTION", &w).tx(tx(1, i.clone(), o.clone())).accepts();
    let mut x = i.clone(); x[3].script = la(); base(LOAN).witness("ACTION", &w).tx(tx(1, x, o.clone())).rejects();
    let mut x = o.clone(); x[2].script = fa(); base(LOAN).witness("ACTION", &w).tx(tx(1, i.clone(), x)).rejects();
}

#[test]
fn full_repayment_zero_debt_is_not_rejected_by_d_check() {
    // d = 0: paid = T, U(T) = C so c = 0; x = 0 adds nothing; LF selected since d == x.
    let i = vec![inp(BN, 1, any()), inp(CA, 0, state(LOAN, true, 0)), inp(PA, 10_450, la())];
    let o = vec![out(BN, 1, burn()), out(PA, 10_450, lf())];
    base(LOAN).witness("ACTION", &full(0)).tx(tx(1, i, o)).accepts();
}

// ---- Liquidation ----

fn liq_tx(locktime: u32) -> Tx {
    let i = vec![inp(CA, 1000, state(LOAN, true, 10_500)), inp(LN, 1, any())];
    let o = vec![out(LN, 1, burn()), out(CA, 1000, any())];
    Tx { locktime, ..tx(0, i, o) }
}

#[test]
fn liquidation_accepts_at_and_after_expiration() {
    base(LOAN).witness("ACTION", &liquidate(10_500)).tx(liq_tx(100)).accepts();
    base(LOAN).witness("ACTION", &liquidate(10_500)).tx(liq_tx(5_000)).accepts();
}

#[test]
fn liquidation_rejects() {
    let w = liquidate(10_500);
    base(LOAN).witness("ACTION", &w).tx(liq_tx(99)).rejects();
    base(LOAN).witness("ACTION", &w).tx(liq_tx(0)).rejects();
    base(LOAN).witness("ACTION", &w).tx(liq_tx(500_000_100)).rejects(); // time, not height
    let mut t = liq_tx(200);
    for x in t.inputs.iter_mut() { x.sequence = 0xffff_ffff; }
    base(LOAN).witness("ACTION", &w).tx(t).rejects(); // all final: effective lock height 0
    let mut t = liq_tx(200); t.index = 1; base(LOAN).witness("ACTION", &w).tx(t).rejects();
    let mut t = liq_tx(200); t.outputs[0].script = any(); base(LOAN).witness("ACTION", &w).tx(t).rejects();
    let mut t = liq_tx(200); t.inputs[1].asset = BN; base(LOAN).witness("ACTION", &w).tx(t).rejects();
    let mut t = liq_tx(200); t.inputs[0].amount = 999; base(LOAN).witness("ACTION", &w).tx(t).rejects();
    let mut t = liq_tx(200); t.inputs[0].script = state(LOAN, false, 10_500); base(LOAN).witness("ACTION", &w).tx(t).rejects();
    // active state with partial collateral: d = 9500 needs c = 905
    let mut t = liq_tx(200);
    t.inputs[0] = inp(CA, 905, state(LOAN, true, 9_500));
    base(LOAN).witness("ACTION", &liquidate(9_500)).tx(t.clone()).accepts();
    t.inputs[0].amount = 906;
    base(LOAN).witness("ACTION", &liquidate(9_500)).tx(t).rejects();
}

#[test]
fn branches_do_not_mix() {
    // An acceptance transaction is not a cancellation or a liquidation.
    let (i, o) = accept_tx(LOAN);
    base(LOAN).witness("ACTION", CANCEL).tx(tx(0, i.clone(), o.clone())).rejects();
    base(LOAN).witness("ACTION", &liquidate(10_500)).tx(Tx { locktime: 200, ..tx(0, i, o) }).rejects();
}
