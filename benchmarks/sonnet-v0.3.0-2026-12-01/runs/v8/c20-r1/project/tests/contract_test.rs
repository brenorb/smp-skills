mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");
const CA: [u8; 32] = [0xc1; 32];
const PA: [u8; 32] = [0xd2; 32];
const SA: [u8; 32] = [0xe3; 32];
const OTHER: [u8; 32] = [0x77; 32];

fn hx(a: [u8; 32]) -> String {
    format!("0x{}", hex::encode(a))
}

fn spend<'a>(selector: &str) -> Spend<'a> {
    Spend::new(include_str!("../simf/contract.simf"))
        .param("COLLATERAL_ASSET", &hx(CA))
        .param("PREMIUM_ASSET", &hx(PA))
        .param("SETTLEMENT_ASSET", &hx(SA))
        .param("COLLATERAL_PER_CONTRACT", "10")
        .param("PREMIUM_PER_COLLATERAL", "3")
        .param("EXPIRY_TIME", "500001000")
        .param("USER_PUBKEY", "@PK1")
        .witness("SELECTOR", selector)
        .witness("USER_SIGHASH_ALL", "@SIG1")
}

fn inp(asset: [u8; 32], amount: u64, script: u8, n: u8) -> Input {
    Input { asset, amount, script: vec![script], txid: [n; 32], ..Default::default() }
}
fn out(asset: [u8; 32], amount: u64, script: u8) -> Output {
    Output { asset, amount, script: vec![script] }
}
fn tx(inputs: Vec<Input>, outputs: Vec<Output>, index: usize) -> Tx {
    Tx { inputs, outputs, index, ..Default::default() }
}
fn reserves() -> Vec<Input> {
    vec![inp(CA, 100, 0x51, 1), inp(PA, 300, 0x51, 2)]
}

// ---------- swap ----------
const SW_CHG: &str = "Left((40, true))";
const SW_ALL: &str = "Left((100, false))";

fn swap_change_outs() -> Vec<Output> {
    vec![out(CA, 60, 0x51), out(PA, 180, 0x51), out(SA, 400, 0x51), out(CA, 40, 0x60), out(PA, 120, 0x61)]
}
fn swap_all_outs() -> Vec<Output> {
    vec![out(SA, 1000, 0x51), out(CA, 100, 0x60), out(PA, 300, 0x61)]
}

#[test]
fn swap_with_change_accepts_both_indices() {
    for i in 0..2 {
        spend(SW_CHG).tx(tx(reserves(), swap_change_outs(), i)).accepts();
    }
}

#[test]
fn swap_zero_change_and_extra_outputs_and_no_sig() {
    // c = c_available leaves zero change on collateral, premium change also zero
    let outs = vec![out(CA, 0, 0x51), out(PA, 0, 0x51), out(SA, 1000, 0x51), out(CA, 100, 0x60), out(PA, 300, 0x61), Output::fee(5)];
    spend("Left((100, true))").witness("USER_SIGHASH_ALL", "@INVALID").tx(tx(reserves(), outs, 0)).accepts();
}

#[test]
fn swap_without_change_accepts_and_ignores_input_assets() {
    spend(SW_ALL).tx(tx(reserves(), swap_all_outs(), 0)).accepts();
    // input asset ids are not compared
    let ins = vec![inp(OTHER, 100, 0x51, 1), inp(OTHER, 300, 0x51, 2)];
    spend(SW_ALL).tx(tx(ins, swap_all_outs(), 1)).accepts();
}

#[test]
fn swap_after_expiry_ok() {
    let t = Tx { locktime: 5000, ..tx(reserves(), swap_all_outs(), 0) };
    spend(SW_ALL).tx(t).accepts();
}

#[test]
fn swap_rejections() {
    let base = || reserves();
    // current index 2
    let mut ins3 = base();
    ins3.push(inp(CA, 1, 0x51, 3));
    spend(SW_CHG).tx(tx(ins3, swap_change_outs(), 2)).rejects();
    // different script at input 1
    let ins = vec![inp(CA, 100, 0x51, 1), inp(PA, 300, 0x53, 2)];
    spend(SW_CHG).tx(tx(ins, swap_change_outs(), 0)).rejects();
    // missing input 1
    spend(SW_ALL).tx(tx(vec![inp(CA, 100, 0x51, 1)], swap_all_outs(), 0)).rejects();
    // no change but partial c
    spend("Left((40, false))").tx(tx(reserves(), swap_change_outs()[2..].to_vec(), 0)).rejects();
    // no change: premium available differs
    let ins = vec![inp(CA, 100, 0x51, 1), inp(PA, 301, 0x51, 2)];
    spend(SW_ALL).tx(tx(ins, swap_all_outs(), 0)).rejects();
    // c exceeds available (borrow)
    spend("Left((101, true))").tx(tx(reserves(), swap_change_outs(), 0)).rejects();
    // premium borrow: p=3*c=300 ok at c=100; make premium available small
    let ins = vec![inp(CA, 100, 0x51, 1), inp(PA, 100, 0x51, 2)];
    spend(SW_CHG).tx(tx(ins, swap_change_outs(), 0)).rejects();
    // 128-bit overflow of product high limb
    spend("Left((18446744073709551615, true))").param("PREMIUM_PER_COLLATERAL", "2")
        .tx(tx(reserves(), swap_change_outs(), 0)).rejects();
    // each output mutation
    let mutate: Vec<Box<dyn Fn(&mut Vec<Output>)>> = vec![
        Box::new(|o| o[0].amount = 61),
        Box::new(|o| o[0].asset = OTHER),
        Box::new(|o| o[0].script = vec![0x99]),
        Box::new(|o| o[1].amount = 181),
        Box::new(|o| o[1].asset = CA),
        Box::new(|o| o[1].script = vec![0x99]),
        Box::new(|o| o[2].amount = 401),
        Box::new(|o| o[2].amount = 399),
        Box::new(|o| o[2].asset = OTHER),
        Box::new(|o| o[2].script = vec![0x99]),
        Box::new(|o| o[3].amount = 39),
        Box::new(|o| o[3].asset = OTHER),
        Box::new(|o| o[4].amount = 121),
        Box::new(|o| o[4].asset = OTHER),
        Box::new(|o| { o.pop(); }),
    ];
    for (n, m) in mutate.iter().enumerate() {
        let mut o = swap_change_outs();
        m(&mut o);
        let r = spend(SW_CHG).tx(tx(reserves(), o, 0)).run();
        assert!(r.is_err(), "mutation {n} accepted");
    }
    // no-change output mutations
    let mutate2: Vec<Box<dyn Fn(&mut Vec<Output>)>> = vec![
        Box::new(|o| o[0].script = vec![0x99]),
        Box::new(|o| o[0].asset = CA),
        Box::new(|o| o[0].amount = 1010),
        Box::new(|o| o[1].amount = 99),
        Box::new(|o| o[2].asset = CA),
    ];
    for (n, m) in mutate2.iter().enumerate() {
        let mut o = swap_all_outs();
        m(&mut o);
        assert!(spend(SW_ALL).tx(tx(reserves(), o, 0)).run().is_err(), "mutation2 {n} accepted");
    }
}

#[test]
fn swap_zero_multiplier() {
    // c=0, s=0 accepted; s != 0 rejected
    let ins = vec![inp(CA, 0, 0x51, 1), inp(PA, 0, 0x51, 2)];
    let outs = vec![out(SA, 0, 0x51), out(CA, 0, 0x60), out(PA, 0, 0x61)];
    spend("Left((0, false))").param("COLLATERAL_PER_CONTRACT", "0").tx(tx(ins.clone(), outs, 0)).accepts();
    let outs = vec![out(SA, 1, 0x51), out(CA, 0, 0x60), out(PA, 0, 0x61)];
    spend("Left((0, false))").param("COLLATERAL_PER_CONTRACT", "0").tx(tx(ins, outs, 0)).rejects();
    spend(SW_ALL).param("COLLATERAL_PER_CONTRACT", "0").tx(tx(reserves(), swap_all_outs(), 0)).rejects();
}

// ---------- withdraw ----------
fn wd_tx() -> Tx {
    tx(vec![inp(SA, 777, 0x51, 1), inp(CA, 5, 0x51, 2)], vec![out(SA, 777, 0x70)], 0)
}

#[test]
fn withdraw_accepts() {
    spend("Right(Left(()))").tx(wd_tx()).accepts();
    // unrelated extra outputs, no time check
    let mut t = wd_tx();
    t.outputs.push(Output::fee(3));
    spend("Right(Left(()))").tx(t).accepts();
}

#[test]
fn withdraw_rejections() {
    let sel = "Right(Left(()))";
    spend(sel).witness("USER_SIGHASH_ALL", "@SIG2").tx(wd_tx()).rejects();
    spend(sel).witness("USER_SIGHASH_ALL", "@INVALID").tx(wd_tx()).rejects();
    let mut t = wd_tx();
    t.index = 1;
    spend(sel).tx(t).rejects();
    let mut t = wd_tx();
    t.inputs[0].asset = OTHER;
    spend(sel).tx(t).rejects();
    let mut t = wd_tx();
    t.outputs[0].amount = 776;
    spend(sel).tx(t).rejects();
    let mut t = wd_tx();
    t.outputs[0].asset = OTHER;
    spend(sel).tx(t).rejects();
    // signature covers outputs
    let mut t = wd_tx();
    t.outputs[0].script = vec![0x71];
    spend(sel).signed_tx(wd_tx()).tx(t).rejects();
    // no output
    let mut t = wd_tx();
    t.outputs.clear();
    spend(sel).tx(t).rejects();
}

// ---------- reclaim ----------
fn rc_tx() -> Tx {
    Tx { locktime: 500_001_000, ..tx(reserves(), vec![out(CA, 100, 0x80), out(PA, 300, 0x81)], 0) }
}

#[test]
fn reclaim_accepts() {
    let sel = "Right(Right(()))";
    spend(sel).tx(rc_tx()).accepts();
    let mut t = rc_tx();
    t.index = 1;
    spend(sel).tx(t).accepts();
    let mut t = rc_tx();
    t.locktime = 600_000_000;
    spend(sel).tx(t).accepts();
    // zero expiry: no extra finality check on this lower bound
    let mut t = rc_tx();
    t.locktime = 0;
    for i in t.inputs.iter_mut() { i.sequence = 0xffff_ffff; }
    spend(sel).param("EXPIRY_TIME", "0").tx(t).accepts();
    // no ratio check
    let mut t = rc_tx();
    t.inputs[1].amount = 1;
    t.outputs[1].amount = 1;
    spend(sel).tx(t).accepts();

}

#[test]
fn reclaim_rejections() {
    let sel = "Right(Right(()))";
    let mut t = rc_tx();
    t.locktime = 500_000_999;
    spend(sel).tx(t).rejects();
    // a height-type locktime never satisfies a time expiry
    let mut t = rc_tx();
    t.locktime = 499_999_999;
    spend(sel).tx(t).rejects();
    // final sequences disable locktime
    let mut t = rc_tx();
    for i in t.inputs.iter_mut() { i.sequence = 0xffff_ffff; }
    spend(sel).tx(t).rejects();

    spend(sel).witness("USER_SIGHASH_ALL", "@SIG2").tx(rc_tx()).rejects();
    spend(sel).witness("USER_SIGHASH_ALL", "@INVALID").tx(rc_tx()).rejects();
    let mut t = rc_tx();
    t.inputs[1].script = vec![0x53];
    spend(sel).tx(t).rejects();
    let mut t = rc_tx();
    t.inputs[0].asset = OTHER;
    spend(sel).tx(t).rejects();
    let mut t = rc_tx();
    t.inputs[1].asset = CA;
    spend(sel).tx(t).rejects();
    let mut t = rc_tx();
    t.outputs[0].amount = 99;
    spend(sel).tx(t).rejects();
    let mut t = rc_tx();
    t.outputs[1].amount = 299;
    spend(sel).tx(t).rejects();
    let mut t = rc_tx();
    t.outputs[0].asset = PA;
    spend(sel).tx(t).rejects();
    let mut t = rc_tx();
    t.outputs[1].asset = CA;
    spend(sel).tx(t).rejects();
    let mut t = rc_tx();
    t.outputs.truncate(1);
    spend(sel).tx(t).rejects();
    let mut ins3 = reserves();
    ins3.push(inp(CA, 1, 0x51, 3));
    spend(sel).tx(Tx { index: 2, inputs: ins3, ..rc_tx() }).rejects();
    spend(sel).signed_tx(rc_tx()).tx(Tx { outputs: vec![out(CA, 100, 0x82), out(PA, 300, 0x81)], ..rc_tx() }).rejects();
}
