mod common;
use common::{sha256, Input, Output, Spend, Tx};
use simplex::simplicityhl::simplicity::bitcoin::secp256k1;
use std::cell::RefCell;

const SOURCE: &str = include_str!("../simf/contract.simf");
const STATE_KEY: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

const CA: [u8; 32] = [0xca; 32];
const PA: [u8; 32] = [0xbb; 32];
const BN: [u8; 32] = [0xb1; 32];
const LN: [u8; 32] = [0x11; 32];
const OTHER: [u8; 32] = [0x77; 32];

fn script(tag: u8) -> Vec<u8> {
    vec![0x01, tag]
}
fn ph() -> Vec<u8> { script(0xa0) }
fn la() -> Vec<u8> { script(0xa1) }
fn lf() -> Vec<u8> { script(0xa2) }
fn fa() -> Vec<u8> { script(0xa3) }
fn ff() -> Vec<u8> { script(0xa4) }
fn burn_script() -> Vec<u8> { vec![0x6a, 0x01, 0x42] }
fn hexlit(b: &[u8]) -> String { format!("0x{}", hex::encode(b)) }

// ---- independent state-script computation (validated against native jets in `probe_*`) ----
fn tagged(tag: &str, msg: &[u8]) -> [u8; 32] {
    let t = sha256(tag.as_bytes());
    sha256(&[&t[..], &t[..], msg].concat())
}
fn tapdata_leaf(v: u64) -> [u8; 32] {
    let mut b = [0u8; 32];
    b[24..].copy_from_slice(&v.to_be_bytes());
    tagged("TapData", &b)
}
fn tapbranch(a: [u8; 32], b: [u8; 32]) -> [u8; 32] {
    let (x, y) = if a <= b { (a, b) } else { (b, a) };
    tagged("TapBranch/elements", &[x, y].concat())
}
fn taptweak(key: [u8; 32], root: [u8; 32]) -> [u8; 32] {
    let k = secp256k1::XOnlyPublicKey::from_slice(&key).unwrap();
    let t = tagged("TapTweak/elements", &[key, root].concat());
    let s = secp256k1::Scalar::from_be_bytes(t).unwrap();
    let (q, _) = k.add_tweak(&secp256k1::Secp256k1::new(), &s).unwrap();
    q.serialize()
}
fn state_key() -> [u8; 32] {
    hex::decode(STATE_KEY).unwrap().try_into().unwrap()
}

#[derive(Clone, Copy)]
struct Cfg { c: u64, p: u64, r: u64, e: u32 }
const CFG: Cfg = Cfg { c: 5000, p: 1000, r: 1000, e: 1000 }; // I = 100, T = 1100, Q(I) = 10

struct Loan { cfg: Cfg, leaf: [u8; 32] }
impl Loan {
    fn new(cfg: Cfg) -> Self {
        let cell = RefCell::new(None);
        let _ = base(cfg)
            .message(|env| {
                *cell.borrow_mut() = Some(env.jet("tapleaf_hash"));
                [0; 32]
            })
            .run();
        let leaf: [u8; 32] = cell.into_inner().unwrap().try_into().unwrap();
        Loan { cfg, leaf }
    }
    /// S(a, d) as raw script bytes 0x5120 || tweaked_x.
    fn s(&self, a: bool, d: u64) -> Vec<u8> {
        let root = tapbranch(tapbranch(self.leaf, tapdata_leaf(a as u64)), tapdata_leaf(d));
        [vec![0x51, 0x20], taptweak(state_key(), root).to_vec()].concat()
    }
    fn spend(&self, sel: &str) -> Spend<'static> {
        base(self.cfg).witness("SEL", sel)
    }
}

fn base<'a>(cfg: Cfg) -> Spend<'a> {
    Spend::new(SOURCE)
        .param("CA", &hexlit(&CA))
        .param("C", &cfg.c.to_string())
        .param("PA", &hexlit(&PA))
        .param("P", &cfg.p.to_string())
        .param("R", &cfg.r.to_string())
        .param("E", &cfg.e.to_string())
        .param("BN", &hexlit(&BN))
        .param("LN", &hexlit(&LN))
        .param("PH", &hexlit(&sha256(&ph())))
        .param("LA", &hexlit(&sha256(&la())))
        .param("LF", &hexlit(&sha256(&lf())))
        .param("FA", &hexlit(&sha256(&fa())))
        .param("FF", &hexlit(&sha256(&ff())))
}

fn inp(asset: [u8; 32], amount: u64, script: Vec<u8>) -> Input {
    Input { asset, amount, script, ..Default::default() }
}
fn out(asset: [u8; 32], amount: u64, script: Vec<u8>) -> Output {
    Output { asset, amount, script }
}
fn tx(index: usize, inputs: Vec<Input>, mut outputs: Vec<Output>) -> Tx {
    outputs.push(Output::fee(500));
    Tx { index, inputs, outputs, ..Default::default() }
}

const ACCEPT: &str = "Left(Left(()))";
const CANCEL: &str = "Left(Right(()))";
fn partial(d: u64, x: u64) -> String { format!("Right(Left(Left(({d}, {x}))))") }
fn full(d: u64) -> String { format!("Right(Left(Right({d})))") }
fn liquidate(d: u64) -> String { format!("Right(Right({d}))") }

// ---------------- probes: Rust helpers equal the native jets ----------------
const PROBE: &str = r#"
fn main() {
    let a: u256 = param::A;
    let b: u256 = param::B;
    let br: u256 = param::BR;
    let td: u256 = param::TD;
    let tw: u256 = param::TW;
    assert!(jet::eq_256(jet::build_tapbranch(a, b), br));
    let ctx: Ctx8 = jet::tapdata_init();
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_32(ctx, a);
    assert!(jet::eq_256(jet::sha_256_ctx_8_finalize(ctx), td));
    assert!(jet::eq_256(jet::build_taptweak(0x50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0, b), tw));
}
"#;

#[test]
fn probe_tap_helpers_match_jets() {
    let a = [0x99u8; 32];
    let mut a_val = [0u8; 32];
    a_val[24..].copy_from_slice(&1234u64.to_be_bytes());
    let b = [0x01u8; 32];
    let run = |a: [u8; 32], b: [u8; 32], td: [u8; 32]| {
        Spend::new(PROBE)
            .param("A", &hexlit(&a))
            .param("B", &hexlit(&b))
            .param("BR", &hexlit(&tapbranch(a, b)))
            .param("TD", &hexlit(&td))
            .param("TW", &hexlit(&taptweak(state_key(), b)))
    };
    // a > b and a < b orderings; tapdata of a zero-extended u64
    run(a_val, b, tapdata_leaf(1234)).accepts();
    run(a_val, a, tapdata_leaf(1234)).accepts();
    run(a_val, b, tapdata_leaf(1235)).rejects();
}

// ---------------- acceptance ----------------
fn acceptance_tx(l: &Loan) -> Tx {
    let t = 1100;
    tx(
        0,
        vec![inp(CA, 5000, l.s(false, t)), inp(LN, 1, script(0x33)), inp(PA, 1000, script(0x34))],
        vec![out(CA, 5000, l.s(true, t)), out(PA, 1000, ph()), out(LN, 1, script(0x35))],
    )
}

#[test]
fn acceptance_accepts() {
    let l = Loan::new(CFG);
    l.spend(ACCEPT).tx(acceptance_tx(&l)).accepts();
    // extra inputs/outputs and arbitrary locktime are not restricted
    let mut t = acceptance_tx(&l);
    t.inputs.push(Input::default());
    t.outputs.push(Output::default());
    t.locktime = 5;
    l.spend(ACCEPT).tx(t).accepts();
}

#[test]
fn acceptance_rejections() {
    let l = Loan::new(CFG);
    let cases: Vec<fn(&Loan, &mut Tx)> = vec![
        |_, t| t.index = 1,
        |l, t| t.inputs[0].script = l.s(true, 1100),
        |l, t| t.inputs[0].script = l.s(false, 1099),
        |_, t| t.inputs[0].amount = 4999,
        |_, t| t.inputs[0].asset = OTHER,
        |l, t| t.outputs[0].script = l.s(false, 1100),
        |_, t| t.outputs[0].amount = 5001,
        |_, t| t.outputs[1].amount = 999,
        |_, t| t.outputs[1].script = la(),
        |_, t| t.outputs[1].asset = OTHER,
        |_, t| t.inputs[1].amount = 2,
        |_, t| t.inputs[1].asset = BN,
        |_, t| t.outputs[2].amount = 2,
        |_, t| t.outputs[2].asset = BN,
        |_, t| { t.inputs.truncate(1); },
    ];
    for f in cases {
        let mut t = acceptance_tx(&l);
        f(&l, &mut t);
        l.spend(ACCEPT).tx(t).rejects();
    }
}

// ---------------- cancellation ----------------
fn cancel_tx(l: &Loan) -> Tx {
    tx(
        0,
        vec![inp(CA, 5000, l.s(false, 1100)), inp(LN, 1, script(0x33)), inp(BN, 1, script(0x36))],
        vec![out(LN, 1, burn_script()), out(BN, 1, vec![0x6a, 0x02, 0xde, 0xad])],
    )
}

#[test]
fn cancellation_accepts() {
    let l = Loan::new(CFG);
    l.spend(CANCEL).tx(cancel_tx(&l)).accepts();
    let mut t = cancel_tx(&l);
    t.outputs.insert(2, out(CA, 5000, script(0x50))); // any collateral destination
    l.spend(CANCEL).tx(t).accepts();
}

#[test]
fn cancellation_rejections() {
    let l = Loan::new(CFG);
    let cases: Vec<fn(&Loan, &mut Tx)> = vec![
        |l, t| t.inputs[0].script = l.s(true, 1100),
        |_, t| t.inputs[0].amount = 5001,
        |_, t| t.outputs[0].script = script(0x60),      // not a burn
        |_, t| t.outputs[1].script = vec![0x6a],        // OP_RETURN without datum 0
        |_, t| t.outputs[0].amount = 2,
        |_, t| t.inputs[2].asset = LN,
        |_, t| t.outputs[1].asset = LN,
        |_, t| { t.inputs.swap(1, 2); },
    ];
    for f in cases {
        let mut t = cancel_tx(&l);
        f(&l, &mut t);
        l.spend(CANCEL).tx(t).rejects();
    }
}

// ---------------- partial repayment ----------------
// U(x) = floor(x * 5000 / 1100)
fn u(x: u64) -> u64 { x * 5000 / 1100 }

#[test]
fn partial_first_installment_finalizes_protocol() {
    let l = Loan::new(CFG);
    // d = 1100 (paid = 0), x = 300: fee_this = 100, protocol_this = 10 = Q(I) -> FF, lender 290 -> LA
    let t = tx(
        1,
        vec![inp(BN, 1, script(0x36)), inp(CA, 5000, l.s(true, 1100))],
        vec![
            out(BN, 1, script(0x37)),
            out(CA, 5000 - u(300), l.s(true, 800)),
            out(PA, 290, la()),
            out(PA, 10, ff()),
        ],
    );
    assert_eq!(5000 - u(300), 3637);
    l.spend(&partial(1100, 300)).tx(t.clone()).accepts();

    let bad: Vec<fn(&Loan, &mut Tx)> = vec![
        |_, t| t.outputs[3].script = fa(),
        |_, t| t.outputs[3].amount = 9,
        |_, t| t.outputs[2].amount = 300,
        |_, t| t.outputs[2].script = lf(),
        |_, t| t.outputs[1].amount = 3638,
        |l, t| t.outputs[1].script = l.s(true, 799),
        |l, t| t.outputs[1].script = l.s(false, 800),
        |_, t| t.outputs[0].asset = OTHER,
        |_, t| t.inputs[0].amount = 2,
        |_, t| t.index = 0,
    ];
    for f in bad {
        let mut t2 = t.clone();
        f(&l, &mut t2);
        l.spend(&partial(1100, 300)).tx(t2).rejects();
    }
    // wrong witnessed debt: input script is S(true, 1100)
    l.spend(&partial(1099, 300)).tx(t).rejects();
}

#[test]
fn partial_first_installment_unfinalized_zero_protocol_outputs_required() {
    let l = Loan::new(CFG);
    // x = 50: fee_this = 50, protocol_this = 5 -> FA, lender 45 -> LA
    let t = tx(
        1,
        vec![inp(BN, 1, script(0x36)), inp(CA, 5000, l.s(true, 1100))],
        vec![out(BN, 1, script(0x37)), out(CA, 5000 - u(50), l.s(true, 1050)), out(PA, 45, la()), out(PA, 5, fa())],
    );
    l.spend(&partial(1100, 50)).tx(t.clone()).accepts();
    // vault outputs are mandatory even when paid == 0
    let mut t2 = t.clone();
    t2.outputs.truncate(3);
    l.spend(&partial(1100, 50)).tx(t2).rejects();

    // x = 0 and x = d are rejected
    l.spend(&partial(1100, 0)).tx(t.clone()).rejects();
    let t3 = tx(
        1,
        vec![inp(BN, 1, script(0x36)), inp(CA, 5000, l.s(true, 1100))],
        vec![out(BN, 1, script(0x37)), out(CA, 0, l.s(true, 0)), out(PA, 1090, la()), out(PA, 10, ff())],
    );
    l.spend(&partial(1100, 1100)).tx(t3).rejects();
}

#[test]
fn partial_later_installment_updates_vaults() {
    let l = Loan::new(CFG);
    // state d = 1050 (paid 50), c = 5000 - U(50) = 4773; x = 100
    // fee_paid 50 -> protocol_paid 5 < 10; fee_this 50 -> protocol_this 5, total 10 -> FF; lender 95
    let c = 5000 - u(50);
    let t = tx(
        1,
        vec![
            inp(BN, 1, script(0x36)),
            inp(CA, c, l.s(true, 1050)),
            inp(PA, 45, la()),
            inp(PA, 5, fa()),
        ],
        vec![
            out(BN, 1, script(0x37)),
            out(CA, c - u(100), l.s(true, 950)),
            out(PA, 140, la()),
            out(PA, 10, ff()),
        ],
    );
    l.spend(&partial(1050, 100)).tx(t.clone()).accepts();
    // the lender input amount is not reconciled with a cumulative entitlement
    let mut t2 = t.clone();
    t2.inputs[2].amount = 7;
    t2.outputs[2].amount = 102;
    l.spend(&partial(1050, 100)).tx(t2).accepts();

    let bad: Vec<fn(&Loan, &mut Tx)> = vec![
        |_, t| t.inputs[2].script = lf(),
        |_, t| t.inputs[2].asset = OTHER,
        |_, t| t.inputs[3].script = ff(),
        |_, t| t.outputs[3].amount = 5,
        |_, t| t.outputs[2].amount = 95,
        |_, t| t.inputs[1].amount = 4772, // collateral validation fails
        |_, t| { t.inputs.truncate(3); },
    ];
    for f in bad {
        let mut t3 = t.clone();
        f(&l, &mut t3);
        l.spend(&partial(1050, 100)).tx(t3).rejects();
    }
}

#[test]
fn partial_after_protocol_finalized_skips_protocol_vault() {
    let l = Loan::new(CFG);
    // d = 800 (paid 300), c = 3637; protocol_paid = 10 >= Q(I): no protocol checks
    let c = 5000 - u(300);
    let t = tx(
        1,
        vec![inp(BN, 1, script(0x36)), inp(CA, c, l.s(true, 800)), inp(PA, 290, la())],
        vec![out(BN, 1, script(0x37)), out(CA, c - u(100), l.s(true, 700)), out(PA, 390, la())],
    );
    l.spend(&partial(800, 100)).tx(t.clone()).accepts();
    // arbitrary input/output at index 3 are ignored
    let mut t2 = t.clone();
    t2.inputs.push(inp(OTHER, 9, script(0x70)));
    t2.outputs.push(out(OTHER, 3, script(0x71)));
    l.spend(&partial(800, 100)).tx(t2).accepts();
}

#[test]
fn installment_floors_do_not_compose() {
    let l = Loan::new(CFG);
    // After two locally accepted partials (1100->800->700) collateral is 3637 - 454 = 3183,
    // but validation at d = 700 requires c + U(400) = c + 1818 = 5000, i.e. c = 3182.
    let c = 5000 - u(300) - u(100);
    assert_eq!(c, 3183);
    assert_eq!(c + u(400), 5001);
    let t = tx(
        1,
        vec![inp(BN, 1, script(0x36)), inp(CA, c, l.s(true, 700)), inp(PA, 390, la())],
        vec![out(BN, 1, burn_script()), out(PA, 1090, lf())],
    );
    l.spend(&full(700)).tx(t.clone()).rejects();
    let mut t2 = t;
    t2.inputs[1].amount = 3182;
    l.spend(&full(700)).tx(t2).accepts();
}

// ---------------- full repayment ----------------
#[test]
fn full_repayment_from_start() {
    let l = Loan::new(CFG);
    // d = 1100, paid 0: lender 1090 -> LF at output 1, protocol 10 -> FF at output 2
    let t = tx(
        1,
        vec![inp(BN, 1, script(0x36)), inp(CA, 5000, l.s(true, 1100))],
        vec![out(BN, 1, burn_script()), out(PA, 1090, lf()), out(PA, 10, ff()), out(CA, 5000, script(0x55))],
    );
    l.spend(&full(1100)).tx(t.clone()).accepts();
    let bad: Vec<fn(&Loan, &mut Tx)> = vec![
        |_, t| t.outputs[0].script = script(0x37), // BN not burned
        |_, t| t.outputs[1].script = la(),
        |_, t| t.outputs[2].script = fa(),
        |_, t| t.outputs[1].amount = 1100,
        |_, t| t.index = 0,
    ];
    for f in bad {
        let mut t2 = t.clone();
        f(&l, &mut t2);
        l.spend(&full(1100)).tx(t2).rejects();
    }
}

#[test]
fn full_repayment_with_vault_inputs() {
    let l = Loan::new(CFG);
    // d = 1050, c = 4773: protocol_paid 5 < 10 -> protocol vault input 3 / output 2
    let c = 5000 - u(50);
    let t = tx(
        1,
        vec![inp(BN, 1, script(0x36)), inp(CA, c, l.s(true, 1050)), inp(PA, 45, la()), inp(PA, 5, fa())],
        vec![out(BN, 1, burn_script()), out(PA, 1090, lf()), out(PA, 10, ff())],
    );
    l.spend(&full(1050)).tx(t.clone()).accepts();
    let mut t2 = t.clone();
    t2.inputs[3].script = ff();
    l.spend(&full(1050)).tx(t2).rejects();

    // d = 800 after protocol finalized: only lender vault, no time limit even past expiration
    let c = 5000 - u(300);
    let t = Tx {
        locktime: 5000,
        ..tx(
            1,
            vec![inp(BN, 1, script(0x36)), inp(CA, c, l.s(true, 800)), inp(PA, 290, la())],
            vec![out(BN, 1, burn_script()), out(PA, 1090, lf())],
        )
    };
    l.spend(&full(800)).tx(t.clone()).accepts();
    let mut t3 = t;
    t3.inputs[2].script = lf();
    l.spend(&full(800)).tx(t3).rejects();
}

// ---------------- liquidation ----------------
fn liquidation_tx(l: &Loan, locktime: u32) -> Tx {
    let c = 5000 - u(300);
    Tx {
        locktime,
        ..tx(
            0,
            vec![inp(CA, c, l.s(true, 800)), inp(LN, 1, script(0x33))],
            vec![out(LN, 1, burn_script())],
        )
    }
}

#[test]
fn liquidation_lock_height_boundary() {
    let l = Loan::new(CFG);
    l.spend(&liquidate(800)).tx(liquidation_tx(&l, 1000)).accepts();
    l.spend(&liquidate(800)).tx(liquidation_tx(&l, 1001)).accepts();
    l.spend(&liquidate(800)).tx(liquidation_tx(&l, 999)).rejects();
    // time-based lock value is a different unit -> rejected
    l.spend(&liquidate(800)).tx(liquidation_tx(&l, 500_000_001)).rejects();
    // all sequences final: effective lock height is zero
    let mut t = liquidation_tx(&l, 1000);
    for i in &mut t.inputs { i.sequence = 0xffff_ffff; }
    l.spend(&liquidate(800)).tx(t).rejects();
}

#[test]
fn liquidation_rejections() {
    let l = Loan::new(CFG);
    let bad: Vec<fn(&Loan, &mut Tx)> = vec![
        |_, t| t.outputs[0].script = script(0x37),
        |_, t| t.inputs[1].asset = BN,
        |_, t| t.inputs[0].amount = 3636,
        |l, t| t.inputs[0].script = l.s(false, 800),
        |_, t| t.index = 1,
    ];
    for f in bad {
        let mut t = liquidation_tx(&l, 1000);
        f(&l, &mut t);
        l.spend(&liquidate(800)).tx(t).rejects();
    }
    l.spend(&liquidate(801)).tx(liquidation_tx(&l, 1000)).rejects();
}

// ---------------- arithmetic edge cases ----------------
#[test]
fn zero_total_debt_divides_to_zero() {
    // P = 0 -> I = 0, T = 0: U(0) = M(0, C, 0) = 0 does not reject.
    let cfg = Cfg { c: 5000, p: 0, r: 1000, e: 10 };
    let l = Loan::new(cfg);
    let t = Tx {
        locktime: 10,
        ..tx(0, vec![inp(CA, 5000, l.s(true, 0)), inp(LN, 1, script(0x33))], vec![out(LN, 1, burn_script())])
    };
    l.spend(&liquidate(0)).tx(t).accepts();
}

#[test]
fn product_overflow_rejects() {
    // P * R overflows u64 even though P*R/10000 would fit.
    let cfg = Cfg { c: 5000, p: 1u64 << 62, r: 8, e: 10 };
    let l = Loan::new(cfg);
    let t = Tx {
        locktime: 10,
        ..tx(0, vec![inp(CA, 5000, l.s(true, 0)), inp(LN, 1, script(0x33))], vec![out(LN, 1, burn_script())])
    };
    l.spend(&liquidate(0)).tx(t.clone()).rejects();
    // same with R = 3: product fits (3 * 2^62 < 2^64)
    let cfg = Cfg { r: 3, ..cfg };
    let l = Loan::new(cfg);
    let i = ((1u64 << 62) * 3) / 10000;
    let tot = (1u64 << 62) + i;
    let t = Tx {
        locktime: 10,
        ..tx(0, vec![inp(CA, 5000, l.s(true, tot)), inp(LN, 1, script(0x33))], vec![out(LN, 1, burn_script())])
    };
    l.spend(&liquidate(tot)).tx(t).accepts();
}
