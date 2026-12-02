mod common;
use common::script::{cmr_for, spk_hash, state_spk};
use common::{Input, Output, Spend, Tx};
use simplex::simplicityhl::simplicity::Cmr;
use std::collections::HashMap;

const SOURCE: &str = include_str!("../simf/contract.simf");

const CA: [u8; 32] = [0xc1; 32];
const PA: [u8; 32] = [0xa1; 32];
const BN: [u8; 32] = [0xb1; 32];
const LN: [u8; 32] = [0xe1; 32];
const OTHER: [u8; 32] = [0x99; 32];
const C: u64 = 1_000_000;
const P: u64 = 100_000;
const T: u64 = 110_000; // P + 10% interest
const EXP: u32 = 1000;

fn h(b: &[u8]) -> String {
    format!("0x{}", hex::encode(b))
}
fn spk32(tag: u8) -> Vec<u8> {
    [vec![0x51, 0x20], vec![tag; 32]].concat()
}
fn ph() -> Vec<u8> { spk32(0x10) }
fn la() -> Vec<u8> { spk32(0x11) }
fn lf() -> Vec<u8> { spk32(0x12) }
fn fa() -> Vec<u8> { spk32(0x13) }
fn ff() -> Vec<u8> { spk32(0x14) }

struct F {
    params: HashMap<String, String>,
    cmr: Cmr,
}
impl F {
    fn new() -> F { F::with(&[]) }
    fn with(over: &[(&str, &str)]) -> F {
        let mut p: HashMap<String, String> = HashMap::new();
        for (k, v) in [
            ("COLLATERAL_ASSET", h(&CA)),
            ("COLLATERAL", C.to_string()),
            ("PRINCIPAL_ASSET", h(&PA)),
            ("PRINCIPAL", P.to_string()),
            ("RATE_BPS", "1000".to_string()),
            ("EXPIRATION", EXP.to_string()),
            ("BORROWER_NFT", h(&BN)),
            ("LENDER_NFT", h(&LN)),
            ("PRINCIPAL_HASH", h(&spk_hash(&ph()))),
            ("LENDER_ACTIVE", h(&spk_hash(&la()))),
            ("LENDER_FINAL", h(&spk_hash(&lf()))),
            ("FEE_ACTIVE", h(&spk_hash(&fa()))),
            ("FEE_FINAL", h(&spk_hash(&ff()))),
        ] {
            p.insert(k.to_string(), v);
        }
        for (k, v) in over {
            p.insert(k.to_string(), v.to_string());
        }
        let cmr = cmr_for(SOURCE, &p);
        F { params: p, cmr }
    }
    fn s(&self, a: bool, d: u64) -> Vec<u8> { state_spk(self.cmr, a, d) }
    fn spend(&self, selector: &str, tx: Tx) -> Spend<'_> {
        let mut s = Spend::new(SOURCE).witness("SELECTOR", selector).tx(tx);
        for (k, v) in &self.params {
            s = s.param(k, v);
        }
        s
    }
    fn coll(&self, c: u64, a: bool, d: u64) -> Input {
        Input { asset: CA, amount: c, script: self.s(a, d), ..Default::default() }
    }
}

fn tok(asset: [u8; 32]) -> Input { Input { asset, amount: 1, ..Default::default() } }
fn inp(asset: [u8; 32], amount: u64, script: Vec<u8>) -> Input { Input { asset, amount, script, ..Default::default() } }
fn out(asset: [u8; 32], amount: u64, script: Vec<u8>) -> Output { Output { asset, amount, script } }
// OP_RETURN with one data push: output_null_datum(i, 0) is Some.
fn burn(asset: [u8; 32]) -> Output { out(asset, 1, vec![0x6a, 0x02, 0xde, 0xad]) }
// OP_RETURN without any push: no datum at index 0, so not a burn for this predicate.
fn bare_op_return(asset: [u8; 32]) -> Output { out(asset, 1, vec![0x6a]) }
fn keep(asset: [u8; 32]) -> Output { out(asset, 1, vec![0x52]) }
fn tx(index: usize, inputs: Vec<Input>, outputs: Vec<Output>) -> Tx {
    Tx { index, inputs, outputs, ..Default::default() }
}

const ACCEPT: &str = "Left(Left(()))";
const CANCEL: &str = "Left(Right(()))";
fn partial(d: u64, x: u64) -> String { format!("Right(Left(Left(({d}, {x}))))") }
fn full(d: u64) -> String { format!("Right(Left(Right({d})))") }
fn liq(d: u64) -> String { format!("Right(Right({d}))") }

// ---------------- acceptance ----------------
fn accept_tx(f: &F) -> Tx {
    tx(
        0,
        vec![f.coll(C, false, T), tok(LN)],
        vec![out(CA, C, f.s(true, T)), out(PA, P, ph()), keep(LN)],
    )
}

#[test]
fn acceptance_accepts() {
    let f = F::new();
    f.spend(ACCEPT, accept_tx(&f)).accepts();
    // Unconstrained: lender NFT scripts, no expiration/locktime, extra outputs, other inputs.
    let mut t = accept_tx(&f);
    t.locktime = 5_000_000;
    t.outputs.push(Output::fee(10));
    t.outputs[2].script = vec![0x77, 0x88];
    t.inputs.push(Input::default());
    f.spend(ACCEPT, t).accepts();
}

#[test]
fn acceptance_rejects() {
    let f = F::new();
    let base = accept_tx(&f);
    let cases: Vec<Box<dyn Fn(&mut Tx)>> = vec![
        Box::new(|t| t.index = 1),
        Box::new(|t| t.inputs[0].amount = C - 1),
        Box::new(|t| t.inputs[0].asset = OTHER),
        Box::new(|t| t.inputs[0].script = vec![0x51]),
        Box::new(|t| t.outputs[0].amount = C - 1),
        Box::new(|t| t.outputs[0].asset = OTHER),
        Box::new(|t| t.outputs[0].script = vec![0x52]),
        Box::new(|t| t.outputs[1].amount = P - 1),
        Box::new(|t| t.outputs[1].asset = OTHER),
        Box::new(|t| t.outputs[1].script = la()),
        Box::new(|t| t.inputs[1].asset = OTHER),
        Box::new(|t| t.inputs[1].amount = 2),
        Box::new(|t| t.outputs[2].asset = OTHER),
        Box::new(|t| t.outputs[2].amount = 2),
        Box::new(|t| { t.outputs.truncate(2); }),
        Box::new(|t| { t.inputs.truncate(1); }),
    ];
    for (i, c) in cases.iter().enumerate() {
        let mut t = base.clone();
        c(&mut t);
        eprintln!("acceptance reject case {i}");
        f.spend(ACCEPT, t).rejects();
    }
    // Active state script is required on the input, not the finalized-style state.
    let mut t = base.clone();
    t.inputs[0].script = f.s(true, T);
    f.spend(ACCEPT, t).rejects();
    let mut t = base.clone();
    t.inputs[0].script = f.s(false, T - 1);
    f.spend(ACCEPT, t).rejects();
}

// ---------------- cancellation ----------------
fn cancel_tx(f: &F) -> Tx {
    tx(
        0,
        vec![f.coll(C, false, T), tok(LN), tok(BN)],
        vec![burn(LN), burn(BN)],
    )
}

#[test]
fn cancellation_accepts() {
    let f = F::new();
    f.spend(CANCEL, cancel_tx(&f)).accepts();
    let mut t = cancel_tx(&f);
    t.locktime = 0;
    t.outputs.push(Output::fee(5));
    f.spend(CANCEL, t).accepts();
}

#[test]
fn cancellation_rejects() {
    let f = F::new();
    let base = cancel_tx(&f);
    let cases: Vec<Box<dyn Fn(&mut Tx)>> = vec![
        Box::new(|t| t.index = 1),
        Box::new(|t| t.inputs[0].amount = C + 1),
        Box::new(|t| t.inputs[0].asset = OTHER),
        Box::new(|t| t.inputs[0].script = vec![0x51]),
        Box::new(|t| t.inputs[1].asset = OTHER),
        Box::new(|t| t.inputs[1].amount = 2),
        Box::new(|t| t.outputs[0] = keep(LN)),
        Box::new(|t| t.outputs[0] = bare_op_return(LN)),
        Box::new(|t| t.outputs[0].asset = OTHER),
        Box::new(|t| t.outputs[0].amount = 2),
        Box::new(|t| t.inputs[2].asset = OTHER),
        Box::new(|t| t.outputs[1] = keep(BN)),
        Box::new(|t| t.outputs[1].amount = 2),
        Box::new(|t| { t.outputs.truncate(1); }),
        Box::new(|t| { t.inputs.truncate(2); }),
    ];
    for (i, c) in cases.iter().enumerate() {
        let mut t = base.clone();
        c(&mut t);
        eprintln!("cancel reject case {i}");
        f.spend(CANCEL, t).rejects();
    }
    let mut t = base.clone();
    t.inputs[0].script = f.s(true, T);
    f.spend(CANCEL, t).rejects();
}

// ---------------- partial repayment ----------------
// d = T (nothing paid yet), x = 11_000: protocol 1_000 finalizes the fee vault.
fn partial_first(f: &F) -> Tx {
    let (d, x) = (T, 11_000u64);
    tx(
        1,
        vec![tok(BN), f.coll(C, true, d)],
        vec![
            keep(BN),
            out(CA, C - 100_000, f.s(true, d - x)),
            out(PA, 10_000, la()),
            out(PA, 1_000, ff()),
        ],
    )
}

#[test]
fn partial_first_installment() {
    let f = F::new();
    let sel = partial(T, 11_000);
    f.spend(&sel, partial_first(&f)).accepts();
    // Time and destinations are unconstrained: any locktime, any BN scripts.
    let mut t = partial_first(&f);
    t.locktime = 900_000_000;
    t.outputs[0].script = vec![0xaa];
    f.spend(&sel, t).accepts();
}

#[test]
fn partial_first_rejects() {
    let f = F::new();
    let sel = partial(T, 11_000);
    let base = partial_first(&f);
    let cases: Vec<Box<dyn Fn(&mut Tx)>> = vec![
        Box::new(|t| t.index = 0),
        Box::new(|t| t.inputs[1].asset = OTHER),
        Box::new(|t| t.inputs[1].amount = C - 1),
        Box::new(|t| t.inputs[0].asset = OTHER),
        Box::new(|t| t.outputs[0].asset = OTHER),
        Box::new(|t| t.outputs[0].amount = 2),
        Box::new(|t| t.outputs[1].amount += 1),
        Box::new(|t| t.outputs[1].amount -= 1),
        Box::new(|t| t.outputs[1].asset = OTHER),
        Box::new(|t| t.outputs[1].script = vec![0x52]),
        Box::new(|t| t.outputs[2].amount = 9_999),
        Box::new(|t| t.outputs[2].asset = OTHER),
        Box::new(|t| t.outputs[2].script = lf()),
        Box::new(|t| t.outputs[3].amount = 999),
        Box::new(|t| t.outputs[3].asset = OTHER),
        Box::new(|t| t.outputs[3].script = fa()),
        Box::new(|t| { t.outputs.truncate(3); }),
    ];
    for (i, c) in cases.iter().enumerate() {
        let mut t = base.clone();
        c(&mut t);
        eprintln!("partial reject case {i}");
        f.spend(&sel, t).rejects();
    }
    // Selector bounds: x == 0, x == d, x > d, d > T.
    for (d, x) in [(T, 0u64), (T, T), (T, T + 1)] {
        f.spend(&partial(d, x), partial_first(&f)).rejects();
    }
    let mut t = partial_first(&f);
    t.inputs[1].script = f.s(true, T + 1);
    f.spend(&partial(T + 1, 11_000), t).rejects();
    // State must be the active one.
    let mut t = partial_first(&f);
    t.inputs[1].script = f.s(false, T);
    f.spend(&sel, t).rejects();
}

#[test]
fn partial_with_lender_vault_input_and_finalized_fee() {
    // d = 99_000, c = 900_000, paid = 11_000 >= I so the protocol vault is not inspected.
    let f = F::new();
    let (d, x) = (99_000u64, 9_900u64);
    let mk = |f: &F| {
        tx(
            1,
            vec![tok(BN), f.coll(900_000, true, d), inp(PA, 10_000, la())],
            vec![keep(BN), out(CA, 810_000, f.s(true, d - x)), out(PA, 19_900, la())],
        )
    };
    let sel = partial(d, x);
    f.spend(&sel, mk(&f)).accepts();
    // Extra output 3 is not required nor inspected.
    let mut t = mk(&f);
    t.outputs.push(out(PA, 777, vec![0x01]));
    f.spend(&sel, t).accepts();
    let cases: Vec<Box<dyn Fn(&mut Tx)>> = vec![
        Box::new(|t| t.inputs[2].asset = OTHER),
        Box::new(|t| t.inputs[2].script = lf()),
        Box::new(|t| t.inputs[2].script = fa()),
        Box::new(|t| t.outputs[2].amount = 19_899),
        Box::new(|t| t.outputs[2].amount = 10_000),
        Box::new(|t| t.outputs[2].script = lf()),
        Box::new(|t| { t.inputs.truncate(2); }),
        Box::new(|t| t.inputs[1].amount = 900_001),
    ];
    for (i, c) in cases.iter().enumerate() {
        let mut t = mk(&f);
        c(&mut t);
        eprintln!("partial2 reject case {i}");
        f.spend(&sel, t).rejects();
    }
}

#[test]
fn partial_protocol_vault_still_active() {
    let f = F::new();
    // Step 1: d = T, x = 5_000 -> protocol 500 (< Q(I) = 1000): FA, lender LA.
    let t1 = tx(
        1,
        vec![tok(BN), f.coll(C, true, T)],
        vec![keep(BN), out(CA, 954_546, f.s(true, 105_000)), out(PA, 4_500, la()), out(PA, 500, fa())],
    );
    f.spend(&partial(T, 5_000), t1.clone()).accepts();
    let mut bad = t1.clone();
    bad.outputs[3].script = ff();
    f.spend(&partial(T, 5_000), bad).rejects();
    // Step 2: d = 105_000, x = 3_000 -> both vaults are consumed and recreated.
    let mk = |f: &F| {
        tx(
            1,
            vec![tok(BN), f.coll(954_546, true, 105_000), inp(PA, 4_500, la()), inp(PA, 500, fa())],
            vec![
                keep(BN),
                out(CA, 954_546 - 27_272, f.s(true, 102_000)),
                out(PA, 7_200, la()),
                out(PA, 800, fa()),
            ],
        )
    };
    let sel = partial(105_000, 3_000);
    f.spend(&sel, mk(&f)).accepts();
    let cases: Vec<Box<dyn Fn(&mut Tx)>> = vec![
        Box::new(|t| t.inputs[3].script = ff()),
        Box::new(|t| t.inputs[3].asset = OTHER),
        Box::new(|t| { t.inputs.truncate(3); }),
        Box::new(|t| t.outputs[3].amount = 799),
        Box::new(|t| t.outputs[3].script = ff()),
        Box::new(|t| t.outputs[2].amount = 7_199),
        Box::new(|t| t.inputs[2].script = fa()),
    ];
    for (i, c) in cases.iter().enumerate() {
        let mut t = mk(&f);
        c(&mut t);
        eprintln!("partial3 reject case {i}");
        f.spend(&sel, t).rejects();
    }
}

#[test]
fn rounding_does_not_compose() {
    // Two locally accepted 5_000 installments leave collateral that the next validation rejects.
    let f = F::new();
    let second = tx(
        1,
        vec![tok(BN), f.coll(954_546, true, 105_000), inp(PA, 4_500, la()), inp(PA, 500, fa())],
        vec![
            keep(BN),
            out(CA, 954_546 - 45_454, f.s(true, 100_000)),
            out(PA, 9_000, la()),
            out(PA, 1_000, ff()),
        ],
    );
    f.spend(&partial(105_000, 5_000), second).accepts();
    // Resulting state (c = 909_092, d = 100_000): cumulative U(10_000) = 90_909 -> sum 1_000_001 != C.
    let stuck = tx(
        1,
        vec![tok(BN), f.coll(909_092, true, 100_000), inp(PA, 9_000, la())],
        vec![burn(BN), out(PA, 109_000, lf())],
    );
    f.spend(&full(100_000), stuck).rejects();
}

// ---------------- full repayment ----------------
#[test]
fn full_repayment_from_start() {
    let f = F::new();
    let mk = |f: &F| {
        tx(1, vec![tok(BN), f.coll(C, true, T)], vec![burn(BN), out(PA, 109_000, lf()), out(PA, 1_000, ff())])
    };
    let sel = full(T);
    f.spend(&sel, mk(&f)).accepts();
    // No time condition, even after expiration.
    let mut t = mk(&f);
    t.locktime = EXP + 100;
    f.spend(&sel, t).accepts();
    let cases: Vec<Box<dyn Fn(&mut Tx)>> = vec![
        Box::new(|t| t.index = 0),
        Box::new(|t| t.outputs[0] = keep(BN)),
        Box::new(|t| t.outputs[0].asset = OTHER),
        Box::new(|t| t.inputs[0].asset = OTHER),
        Box::new(|t| t.inputs[1].amount = C - 1),
        Box::new(|t| t.outputs[1].script = la()),
        Box::new(|t| t.outputs[1].amount = 108_999),
        Box::new(|t| t.outputs[1].asset = OTHER),
        Box::new(|t| t.outputs[2].script = fa()),
        Box::new(|t| t.outputs[2].amount = 1_001),
        Box::new(|t| { t.outputs.truncate(2); }),
    ];
    for (i, c) in cases.iter().enumerate() {
        let mut t = mk(&f);
        c(&mut t);
        eprintln!("full reject case {i}");
        f.spend(&sel, t).rejects();
    }
}

#[test]
fn full_repayment_after_partials() {
    let f = F::new();
    let mk = |f: &F| {
        tx(
            1,
            vec![tok(BN), f.coll(810_000, true, 89_100), inp(PA, 19_900, la())],
            vec![burn(BN), out(PA, 109_000, lf())],
        )
    };
    let sel = full(89_100);
    f.spend(&sel, mk(&f)).accepts();
    // A finalized protocol vault is neither required nor inspected.
    let mut t = mk(&f);
    t.outputs.push(out(PA, 1, vec![0x01]));
    f.spend(&sel, t).accepts();
    let cases: Vec<Box<dyn Fn(&mut Tx)>> = vec![
        Box::new(|t| t.inputs[2].script = lf()),
        Box::new(|t| t.inputs[2].asset = OTHER),
        Box::new(|t| t.outputs[1].script = la()),
        Box::new(|t| t.outputs[1].amount = 108_999),
        Box::new(|t| t.inputs[1].amount = 809_999),
        Box::new(|t| { t.inputs.truncate(2); }),
    ];
    for (i, c) in cases.iter().enumerate() {
        let mut t = mk(&f);
        c(&mut t);
        eprintln!("full2 reject case {i}");
        f.spend(&sel, t).rejects();
    }
}

#[test]
fn full_repayment_with_active_protocol_vault() {
    // d = 105_000, c = 954_546, paid = 5_000: protocol_paid = 500 < 1000, fee_this = 5_000 -> 500, total 1000 -> FF.
    let f = F::new();
    let mk = |f: &F| {
        tx(
            1,
            vec![tok(BN), f.coll(954_546, true, 105_000), inp(PA, 4_500, la()), inp(PA, 500, fa())],
            vec![burn(BN), out(PA, 4_500 + 104_500, lf()), out(PA, 1_000, ff())],
        )
    };
    let sel = full(105_000);
    f.spend(&sel, mk(&f)).accepts();
    let mut t = mk(&f);
    t.outputs[2].script = fa();
    f.spend(&sel, t).rejects();
    let mut t = mk(&f);
    t.inputs.truncate(3);
    f.spend(&sel, t).rejects();
}

#[test]
fn zero_denominator_full_repayment() {
    // P = 0, R = 0 -> T = 0; divide_64(x, 0) = 0, so U(0) = 0 and d = 0 is accepted (no d > 0 check).
    let f = F::with(&[("PRINCIPAL", "0"), ("RATE_BPS", "0")]);
    let t = tx(1, vec![tok(BN), f.coll(C, true, 0)], vec![burn(BN), out(PA, 0, lf()), out(PA, 0, ff())]);
    f.spend(&full(0), t).accepts();
}

#[test]
fn product_overflow_rejects() {
    // P * R exceeds u64: M rejects, so every branch rejects.
    let f = F::with(&[("PRINCIPAL", "9223372036854775807"), ("RATE_BPS", "10000")]);
    let mut t = accept_tx(&f);
    t.inputs[0].amount = C;
    f.spend(ACCEPT, t).rejects();
    // Checked T = P + I overflow: P = 2^63 + .. with R = 10000 gives I = P (fits), T overflows u64.
    let f = F::with(&[("PRINCIPAL", "10000000000000000000"), ("RATE_BPS", "10000")]);
    f.spend(CANCEL, cancel_tx(&f)).rejects();
}

// ---------------- liquidation ----------------
fn liq_tx(f: &F, locktime: u32) -> Tx {
    Tx { locktime, ..tx(0, vec![f.coll(C, true, T), tok(LN)], vec![burn(LN)]) }
}

#[test]
fn liquidation_accepts_at_and_after_expiration() {
    let f = F::new();
    f.spend(&liq(T), liq_tx(&f, EXP)).accepts();
    f.spend(&liq(T), liq_tx(&f, EXP + 50)).accepts();
    // No borrower NFT burn, vault update or payout destination.
    let mut t = liq_tx(&f, EXP);
    t.outputs.push(out(CA, 5, vec![0x01]));
    f.spend(&liq(T), t).accepts();
}

#[test]
fn liquidation_rejects() {
    let f = F::new();
    let sel = liq(T);
    f.spend(&sel, liq_tx(&f, EXP - 1)).rejects();
    f.spend(&sel, liq_tx(&f, 0)).rejects();
    // Final sequences make the effective lock zero.
    let mut t = liq_tx(&f, EXP + 10);
    t.inputs[0].sequence = 0xffff_ffff;
    t.inputs[1].sequence = 0xffff_ffff;
    f.spend(&sel, t).rejects();
    // A time-based lock is not a height.
    f.spend(&sel, liq_tx(&f, 600_000_000)).rejects();
    let cases: Vec<Box<dyn Fn(&mut Tx)>> = vec![
        Box::new(|t| t.index = 1),
        Box::new(|t| t.inputs[0].asset = OTHER),
        Box::new(|t| t.inputs[0].amount = C - 1),
        Box::new(|t| t.inputs[0].script = vec![0x51]),
        Box::new(|t| t.inputs[0].script = f_s_inactive()),
        Box::new(|t| t.inputs[1].asset = OTHER),
        Box::new(|t| t.outputs[0] = keep(LN)),
        Box::new(|t| t.outputs[0].asset = OTHER),
        Box::new(|t| t.outputs[0].amount = 2),
        Box::new(|t| { t.outputs.clear(); }),
    ];
    for (i, c) in cases.iter().enumerate() {
        let mut t = liq_tx(&f, EXP);
        c(&mut t);
        eprintln!("liq reject case {i}");
        f.spend(&sel, t).rejects();
    }
    // Wrong collateral for the claimed debt state: c + U(T - d) != C.
    let mut t = liq_tx(&f, EXP);
    t.inputs[0] = f.coll(C, true, 99_000);
    f.spend(&liq(99_000), t).rejects();
    // Debt selector must match the input state script.
    f.spend(&liq(99_000), liq_tx(&f, EXP)).rejects();
}

fn f_s_inactive() -> Vec<u8> {
    // Inactive-state script (a = false) of the same program.
    F::new().s(false, T)
}

#[test]
fn liquidation_with_partially_repaid_collateral() {
    let f = F::new();
    let t = Tx {
        locktime: EXP,
        ..tx(0, vec![f.coll(900_000, true, 99_000), tok(LN)], vec![burn(LN)])
    };
    f.spend(&liq(99_000), t).accepts();
}

#[test]
fn selector_branches_are_exclusive() {
    // A liquidation-shaped transaction does not pass as a repayment.
    let f = F::new();
    f.spend(&full(T), liq_tx(&f, EXP)).rejects();
    f.spend(ACCEPT, liq_tx(&f, EXP)).rejects();
}
