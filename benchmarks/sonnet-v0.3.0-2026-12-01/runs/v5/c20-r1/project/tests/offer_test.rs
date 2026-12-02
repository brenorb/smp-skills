mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

const COLL: [u8; 32] = [1; 32];
const PREM: [u8; 32] = [2; 32];
const SETT: [u8; 32] = [3; 32];
const OTHER: [u8; 32] = [9; 32];
const RES: [u8; 1] = [0x51]; // reserve script (default input script)

fn lit(a: [u8; 32]) -> &'static str {
    Box::leak(format!("0x{}", hex::encode(a)).into_boxed_str())
}

fn base<'a>(path: &str, sig: &str) -> Spend<'a> {
    Spend::new(SOURCE)
        .param("COLLATERAL_ASSET_ID", lit(COLL))
        .param("PREMIUM_ASSET_ID", lit(PREM))
        .param("SETTLEMENT_ASSET_ID", lit(SETT))
        .param("COLLATERAL_PER_CONTRACT", "10")
        .param("PREMIUM_PER_COLLATERAL", "3")
        .param("EXPIRY_TIME", "500001000")
        .param("USER_PUBKEY", "@PK1")
        .witness("PATH", Box::leak(path.to_string().into_boxed_str()))
        .witness("USER_SIGHASH_ALL", Box::leak(sig.to_string().into_boxed_str()))
}

fn swap<'a>(c: u64, change: bool) -> Spend<'a> {
    base(&format!("Left(({c}, {change}))"), "@INVALID")
}
fn withdraw<'a>() -> Spend<'a> {
    base("Right(Left(()))", "@SIG1")
}
fn reclaim<'a>() -> Spend<'a> {
    base("Right(Right(()))", "@SIG1")
}

fn inp(asset: [u8; 32], amount: u64) -> Input {
    Input { asset, amount, script: RES.to_vec(), ..Default::default() }
}
fn out(asset: [u8; 32], amount: u64) -> Output {
    Output { asset, amount, script: RES.to_vec() }
}

// Reserves: 100 collateral, 300 premium. c=5 => p=15, s=50.
fn swap_tx(outputs: Vec<Output>, index: usize) -> Tx {
    Tx { inputs: vec![inp(COLL, 100), inp(PREM, 300)], outputs, index, ..Default::default() }
}
fn change_outs() -> Vec<Output> {
    vec![out(COLL, 95), out(PREM, 285), out(SETT, 50), out(COLL, 5), out(PREM, 15)]
}
fn nochange_outs() -> Vec<Output> {
    vec![out(SETT, 1000), out(COLL, 100), out(PREM, 300)]
}
fn with(mut v: Vec<Output>, i: usize, o: Output) -> Vec<Output> {
    v[i] = o;
    v
}

#[test]
fn swap_change_accepts_at_both_indices() {
    swap(5, true).tx(swap_tx(change_outs(), 0)).accepts();
    swap(5, true).tx(swap_tx(change_outs(), 1)).accepts();
}

#[test]
fn swap_no_change_full_exchange() {
    swap(100, false).tx(swap_tx(nochange_outs(), 0)).accepts();
    swap(100, false).tx(swap_tx(nochange_outs(), 1)).accepts();
}

#[test]
fn swap_no_change_requires_full_amounts() {
    swap(5, false).tx(swap_tx(vec![out(SETT, 50), out(COLL, 5), out(PREM, 15)], 0)).rejects();
    // c matches collateral but premium differs
    let tx = Tx { inputs: vec![inp(COLL, 100), inp(PREM, 301)], outputs: nochange_outs(), ..Default::default() };
    swap(100, false).tx(tx).rejects();
}

#[test]
fn swap_zero_change_allowed() {
    let outs = vec![out(COLL, 0), out(PREM, 0), out(SETT, 1000), out(COLL, 100), out(PREM, 300)];
    swap(100, true).tx(swap_tx(outs, 0)).accepts();
}

#[test]
fn swap_change_borrow_rejects() {
    // c=101 > c_available
    let outs = vec![out(COLL, 0), out(PREM, 0), out(SETT, 1010), out(COLL, 101), out(PREM, 303)];
    swap(101, true).tx(swap_tx(outs, 0)).rejects();
    // premium side borrow: p_available too small
    let tx = Tx { inputs: vec![inp(COLL, 100), inp(PREM, 14)], outputs: change_outs(), ..Default::default() };
    swap(5, true).tx(tx).rejects();
}

#[test]
fn swap_product_overflow_rejects() {
    let s = swap(2, true).param("PREMIUM_PER_COLLATERAL", "18446744073709551615");
    s.tx(swap_tx(change_outs(), 0)).rejects();
    // product exactly fits in u64: 1 * u64::MAX with no change needs p == available
    let max = u64::MAX;
    let tx = Tx { inputs: vec![inp(COLL, 1), inp(PREM, max)], outputs: vec![out(SETT, 10), out(COLL, 1), out(PREM, max)], ..Default::default() };
    swap(1, false).param("PREMIUM_PER_COLLATERAL", "18446744073709551615").tx(tx).accepts();
}

#[test]
fn swap_index_and_script_requirements() {
    let three = Tx {
        inputs: vec![inp(COLL, 100), inp(PREM, 300), inp(PREM, 1)],
        outputs: change_outs(),
        index: 2,
        ..Default::default()
    };
    swap(5, true).tx(three).rejects();
    let mut i1 = inp(PREM, 300);
    i1.script = vec![0x53];
    let tx = Tx { inputs: vec![inp(COLL, 100), i1], outputs: change_outs(), ..Default::default() };
    swap(5, true).tx(tx).rejects();
}

#[test]
fn swap_does_not_compare_input_assets() {
    let tx = Tx { inputs: vec![inp(OTHER, 100), inp(OTHER, 300)], outputs: change_outs(), ..Default::default() };
    swap(5, true).tx(tx).accepts();
}

#[test]
fn swap_needs_no_signature_or_time_and_free_recipients() {
    let mut outs = change_outs();
    outs[3].script = vec![0x99];
    outs[4].script = vec![0x98];
    let tx = Tx { locktime: 2_000_000, ..swap_tx(outs, 0) };
    swap(5, true).tx(tx).accepts();
    swap(5, true).tx(Tx { locktime: 0, ..swap_tx(change_outs(), 0) }).accepts();
}

#[test]
fn swap_settlement_checks() {
    // not a multiple of the rate
    swap(5, true).tx(swap_tx(with(change_outs(), 2, out(SETT, 51)), 0)).rejects();
    swap(5, true).tx(swap_tx(with(change_outs(), 2, out(SETT, 49)), 0)).rejects();
    swap(5, true).tx(swap_tx(with(change_outs(), 2, out(SETT, 60)), 0)).rejects();
    // wrong asset / script
    swap(5, true).tx(swap_tx(with(change_outs(), 2, out(OTHER, 50)), 0)).rejects();
    let mut o = out(SETT, 50);
    o.script = vec![0x77];
    swap(5, true).tx(swap_tx(with(change_outs(), 2, o), 0)).rejects();
}

#[test]
fn swap_recipient_and_change_checks() {
    for (i, o) in [
        (0, out(COLL, 94)),
        (0, out(PREM, 95)),
        (1, out(PREM, 284)),
        (1, out(COLL, 285)),
        (3, out(COLL, 4)),
        (3, out(PREM, 5)),
        (4, out(PREM, 14)),
        (4, out(COLL, 15)),
    ] {
        swap(5, true).tx(swap_tx(with(change_outs(), i, o), 0)).rejects();
    }
    // change output scripts must match reserves
    let mut o = out(COLL, 95);
    o.script = vec![0x44];
    swap(5, true).tx(swap_tx(with(change_outs(), 0, o), 0)).rejects();
    let mut o = out(PREM, 285);
    o.script = vec![0x44];
    swap(5, true).tx(swap_tx(with(change_outs(), 1, o), 0)).rejects();
    // missing outputs
    let mut short = change_outs();
    short.pop();
    swap(5, true).tx(swap_tx(short, 0)).rejects();
    // no-change layout used with change flag
    swap(5, true).tx(swap_tx(nochange_outs(), 0)).rejects();
}

#[test]
fn swap_zero_multiplier_requires_zero() {
    let z = |c: u64, s: u64| {
        let outs = vec![out(COLL, 100), out(PREM, 300), out(SETT, s), out(COLL, c), out(PREM, 3 * c)];
        swap(c, true).param("COLLATERAL_PER_CONTRACT", "0").tx(swap_tx(outs, 0))
    };
    z(0, 0).accepts();
    z(0, 5).rejects();
    z(1, 0).rejects();
}

#[test]
fn swap_missing_or_confidential_input_amounts_reject() {
    let tx = Tx { inputs: vec![inp(COLL, 100)], outputs: change_outs(), ..Default::default() };
    swap(5, true).tx(tx).rejects();
}

// ---------- withdrawal ----------
fn wtx(outputs: Vec<Output>) -> Tx {
    Tx { inputs: vec![inp(SETT, 70)], outputs, ..Default::default() }
}

#[test]
fn withdraw_accepts() {
    withdraw().tx(wtx(vec![out(SETT, 70)])).accepts();
    // any script, extra inputs/outputs, no time restriction
    let mut o = out(SETT, 70);
    o.script = vec![0x55];
    let tx = Tx {
        inputs: vec![inp(SETT, 70), inp(SETT, 5)],
        outputs: vec![o, out(SETT, 5)],
        locktime: 0,
        ..Default::default()
    };
    withdraw().tx(tx).accepts();
}

#[test]
fn withdraw_rejects() {
    withdraw().tx(wtx(vec![out(SETT, 69)])).rejects();
    withdraw().tx(wtx(vec![out(SETT, 71)])).rejects();
    withdraw().tx(wtx(vec![out(OTHER, 70)])).rejects();
    withdraw().tx(wtx(vec![out(PREM, 70)])).rejects();
    withdraw().tx(Tx { inputs: vec![inp(COLL, 70)], outputs: vec![out(SETT, 70)], ..Default::default() }).rejects();
    withdraw()
        .tx(Tx { inputs: vec![inp(SETT, 70), inp(SETT, 70)], outputs: vec![out(SETT, 70)], index: 1, ..Default::default() })
        .rejects();
    base("Right(Left(()))", "@SIG2").tx(wtx(vec![out(SETT, 70)])).rejects();
    base("Right(Left(()))", "@INVALID").tx(wtx(vec![out(SETT, 70)])).rejects();
    withdraw().tx(Tx { inputs: vec![inp(SETT, 70)], outputs: vec![], ..Default::default() }).rejects();
}

#[test]
fn withdraw_signature_covers_outputs() {
    withdraw().signed_tx(wtx(vec![out(SETT, 70)])).tx(wtx(vec![out(SETT, 70), out(SETT, 0)])).rejects();
}

// ---------- reclaim ----------
const T: u32 = 500_001_000;
fn rtx(lock: u32, seq: u32, index: usize, outputs: Vec<Output>) -> Tx {
    let mut a = inp(COLL, 100);
    let mut b = inp(PREM, 300);
    a.sequence = seq;
    b.sequence = seq;
    let lock = if lock == 1000 { T } else { lock }; // 1000 = "the valid expiry lock" shorthand
    Tx { locktime: lock, inputs: vec![a, b], outputs, index, ..Default::default() }
}
fn rout() -> Vec<Output> {
    vec![out(COLL, 100), out(PREM, 300)]
}

#[test]
fn reclaim_accepts_at_boundary() {
    reclaim().tx(rtx(T, 0xfffffffe, 0, rout())).accepts();
    reclaim().tx(rtx(T, 0xfffffffe, 1, rout())).accepts();
    reclaim().tx(rtx(T + 5000, 0xfffffffe, 0, rout())).accepts();
    // unconstrained recipient scripts
    let mut o = rout();
    o[0].script = vec![0x12];
    o[1].script = vec![0x13];
    reclaim().tx(rtx(T, 0xfffffffe, 0, o)).accepts();
    // zero expiry: lower bound 0 is satisfied only by... check_lock_time(0) needs no lock
    reclaim().param("EXPIRY_TIME", "0").tx(rtx(0, 0xfffffffe, 0, rout())).accepts();
}

#[test]
fn reclaim_timelock_rejects() {
    reclaim().tx(rtx(T - 1, 0xfffffffe, 0, rout())).rejects();
    reclaim().tx(rtx(T, 0xffffffff, 0, rout())).rejects();
    // a height-unit locktime does not satisfy a time-unit expiry
    reclaim().tx(rtx(499_999_999, 0xfffffffe, 0, rout())).rejects();
    reclaim().tx(rtx(0, 0xfffffffe, 0, rout())).rejects();
}

#[test]
fn reclaim_requirement_rejections() {
    let ok = |o: Vec<Output>| reclaim().tx(rtx(1000, 0xfffffffe, 0, o));
    ok(vec![out(COLL, 99), out(PREM, 300)]).rejects();
    ok(vec![out(COLL, 100), out(PREM, 299)]).rejects();
    ok(vec![out(PREM, 100), out(PREM, 300)]).rejects();
    ok(vec![out(COLL, 100), out(COLL, 300)]).rejects();
    ok(vec![out(COLL, 100)]).rejects();
    ok(vec![out(PREM, 300), out(COLL, 100)]).rejects();
    // wrong signature
    base("Right(Right(()))", "@SIG2").tx(rtx(1000, 0xfffffffe, 0, rout())).rejects();
    base("Right(Right(()))", "@INVALID").tx(rtx(1000, 0xfffffffe, 0, rout())).rejects();
    // input assets
    let mut t = rtx(1000, 0xfffffffe, 0, rout());
    t.inputs[0].asset = PREM;
    reclaim().tx(t).rejects();
    let mut t = rtx(1000, 0xfffffffe, 0, rout());
    t.inputs[1].asset = COLL;
    reclaim().tx(t).rejects();
    // differing scripts
    let mut t = rtx(1000, 0xfffffffe, 0, rout());
    t.inputs[1].script = vec![0x53];
    reclaim().tx(t).rejects();
    // index 2
    let mut t = rtx(1000, 0xfffffffe, 2, rout());
    t.inputs.push(inp(PREM, 1));
    reclaim().tx(t).rejects();
}

#[test]
fn reclaim_signature_covers_outputs() {
    let t = rtx(1000, 0xfffffffe, 0, rout());
    let mut changed = rtx(1000, 0xfffffffe, 0, rout());
    changed.outputs[0].script = vec![0x66];
    reclaim().signed_tx(t).tx(changed).rejects();
}

#[test]
fn signature_witness_is_read_but_unused_for_swap() {
    // garbage-but-well-typed signature in a swap path is accepted
    base("Left((5, true))", "@SIG2").tx(swap_tx(change_outs(), 0)).accepts();
}
