mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

const COLL: [u8; 32] = [0x11; 32];
const PREM: [u8; 32] = [0x22; 32];
const SETL: [u8; 32] = [0x33; 32];
const OTHER: [u8; 32] = [0x44; 32];
const A: u8 = 0x51; // shared script (script bytes; hash is compared by the contract)

fn hex32(b: [u8; 32]) -> String {
    format!("0x{}", hex::encode(b))
}

fn base(cpc: u64, ppc: u64, expiry: u32) -> Spend<'static> {
    Spend::new(SOURCE)
        .param("COLLATERAL_ASSET", &hex32(COLL))
        .param("PREMIUM_ASSET", &hex32(PREM))
        .param("SETTLEMENT_ASSET", &hex32(SETL))
        .param("COLLATERAL_PER_CONTRACT", &cpc.to_string())
        .param("PREMIUM_PER_COLLATERAL", &ppc.to_string())
        .param("EXPIRY_TIME", &expiry.to_string())
        .param("USER_PUBKEY", "@PK1")
        .witness("USER_SIGHASH_ALL", "@SIG1")
}

fn swap(c: u64, change: bool) -> Spend<'static> {
    base(10, 3, 1000).witness("SELECTOR", &format!("Left(({c}, {change}))"))
}
fn withdraw() -> Spend<'static> {
    base(10, 3, 1000).witness("SELECTOR", "Right(Left(()))")
}
fn reclaim() -> Spend<'static> {
    base(10, 3, EXP).witness("SELECTOR", "Right(Right(()))")
}
const EXP: u32 = 500_000_100;

fn inp(asset: [u8; 32], amount: u64, script: u8) -> Input {
    Input { asset, amount, script: vec![script], ..Default::default() }
}
fn out(asset: [u8; 32], amount: u64, script: u8) -> Output {
    Output { asset, amount, script: vec![script] }
}

// reserves: collateral 100, premium 300; CPC=10, PPC=3
fn swap_inputs() -> Vec<Input> {
    vec![inp(COLL, 100, A), Input { txid: [7; 32], ..inp(PREM, 300, A) }]
}
// c=5 -> p=15, s=50 with change
fn change_tx() -> Tx {
    Tx {
        inputs: swap_inputs(),
        outputs: vec![
            out(COLL, 95, A),
            out(PREM, 285, A),
            out(SETL, 50, A),
            out(COLL, 5, 0x60),
            out(PREM, 15, 0x61),
        ],
        ..Default::default()
    }
}
fn full_tx() -> Tx {
    Tx {
        inputs: swap_inputs(),
        outputs: vec![out(SETL, 1000, A), out(COLL, 100, 0x60), out(PREM, 300, 0x61)],
        ..Default::default()
    }
}
fn with_out(mut tx: Tx, i: usize, o: Output) -> Tx {
    tx.outputs[i] = o;
    tx
}

#[test]
fn swap_with_change_accepts() {
    swap(5, true).tx(change_tx()).accepts();
    // executing from input 1 as well
    swap(5, true).tx(Tx { index: 1, ..change_tx() }).accepts();
}

#[test]
fn swap_needs_no_signature_or_time() {
    swap(5, true).witness("USER_SIGHASH_ALL", "@INVALID").tx(change_tx()).accepts();
    swap(5, true)
        .tx(Tx { locktime: 999_999, ..change_tx() })
        .accepts();
    // after expiry, final sequences
    let mut tx = change_tx();
    for i in tx.inputs.iter_mut() {
        i.sequence = 0xffff_ffff;
    }
    swap(5, true).tx(tx).accepts();
}

#[test]
fn swap_zero_change_and_zero_exchange() {
    // change to exactly zero reserves
    let tx = Tx {
        inputs: swap_inputs(),
        outputs: vec![
            out(COLL, 0, A),
            out(PREM, 0, A),
            out(SETL, 1000, A),
            out(COLL, 100, 0x60),
            out(PREM, 300, 0x61),
        ],
        ..Default::default()
    };
    swap(100, true).tx(tx).accepts();
    // c = 0
    let tx = Tx {
        inputs: swap_inputs(),
        outputs: vec![out(COLL, 100, A), out(PREM, 300, A), out(SETL, 0, A), out(COLL, 0, 9), out(PREM, 0, 9)],
        ..Default::default()
    };
    swap(0, true).tx(tx).accepts();
}

#[test]
fn swap_without_change() {
    swap(100, false).tx(full_tx()).accepts();
    // partial exchange without change is rejected
    let tx = Tx {
        inputs: swap_inputs(),
        outputs: vec![out(SETL, 50, A), out(COLL, 5, 0x60), out(PREM, 15, 0x61)],
        ..Default::default()
    };
    swap(5, false).tx(tx).rejects();
    // right collateral but premium reserve differs
    let mut tx = full_tx();
    tx.inputs[1].amount = 301;
    tx.outputs[2].amount = 300;
    swap(100, false).tx(tx).rejects();
}

#[test]
fn swap_input_assets_not_compared() {
    let mut tx = change_tx();
    tx.inputs[0].asset = OTHER;
    tx.inputs[1].asset = OTHER;
    swap(5, true).tx(tx).accepts();
}

#[test]
fn swap_index_and_scripts() {
    swap(5, true).tx(Tx { index: 2, inputs: vec![inp(COLL, 100, A), inp(PREM, 300, A), Input { txid: [8; 32], ..inp(PREM, 1, A) }], ..change_tx() }).rejects();
    let mut tx = change_tx();
    tx.inputs[1].script = vec![0x53];
    swap(5, true).tx(tx).rejects();
    // single input only: input 1 missing
    swap(5, true).tx(Tx { inputs: vec![inp(COLL, 100, A)], ..change_tx() }).rejects();
}

#[test]
fn swap_change_outputs_checked() {
    swap(5, true).tx(with_out(change_tx(), 0, out(COLL, 94, A))).rejects();
    swap(5, true).tx(with_out(change_tx(), 0, out(COLL, 95, 0x70))).rejects();
    swap(5, true).tx(with_out(change_tx(), 0, out(OTHER, 95, A))).rejects();
    swap(5, true).tx(with_out(change_tx(), 1, out(PREM, 284, A))).rejects();
    swap(5, true).tx(with_out(change_tx(), 1, out(PREM, 285, 0x70))).rejects();
    swap(5, true).tx(with_out(change_tx(), 1, out(COLL, 285, A))).rejects();
}

#[test]
fn swap_settlement_and_recipients_checked() {
    swap(5, true).tx(with_out(change_tx(), 2, out(SETL, 51, A))).rejects(); // remainder
    swap(5, true).tx(with_out(change_tx(), 2, out(SETL, 60, A))).rejects(); // quotient
    swap(5, true).tx(with_out(change_tx(), 2, out(SETL, 50, 0x70))).rejects(); // script
    swap(5, true).tx(with_out(change_tx(), 2, out(OTHER, 50, A))).rejects(); // asset
    swap(5, true).tx(with_out(change_tx(), 3, out(COLL, 4, 0x60))).rejects();
    swap(5, true).tx(with_out(change_tx(), 3, out(OTHER, 5, 0x60))).rejects();
    swap(5, true).tx(with_out(change_tx(), 4, out(PREM, 14, 0x61))).rejects();
    swap(5, true).tx(with_out(change_tx(), 4, out(OTHER, 15, 0x61))).rejects();
    // recipient scripts are unconstrained
    swap(5, true).tx(with_out(change_tx(), 3, out(COLL, 5, A))).accepts();
    // missing outputs
    let mut tx = change_tx();
    tx.outputs.truncate(4);
    swap(5, true).tx(tx).rejects();
}

#[test]
fn swap_arithmetic_limits() {
    // borrow: c > c_available
    let tx = Tx {
        inputs: swap_inputs(),
        outputs: vec![out(COLL, 0, A), out(PREM, 0, A), out(SETL, 1010, A), out(COLL, 101, 9), out(PREM, 303, 9)],
        ..Default::default()
    };
    swap(101, true).tx(tx).rejects();
    // premium borrow only: p_available too small
    let mut tx = change_tx();
    tx.inputs[1].amount = 14;
    swap(5, true).tx(tx).rejects();
    // 128-bit product high limb nonzero
    let spend = base(1, u64::MAX, 1000).witness("SELECTOR", "Left((2, true))");
    let tx = Tx {
        inputs: vec![inp(COLL, 5, A), Input { txid: [7; 32], ..inp(PREM, 5, A) }],
        outputs: vec![out(COLL, 3, A), out(PREM, 5, A), out(SETL, 2, A), out(COLL, 2, 9), out(PREM, 0, 9)],
        ..Default::default()
    };
    spend.tx(tx).rejects();
    // product fits exactly in 64 bits: u64::MAX * 1
    let spend = base(1, u64::MAX, 1000).witness("SELECTOR", "Left((1, true))");
    let tx = Tx {
        inputs: vec![inp(COLL, 1, A), Input { txid: [7; 32], ..inp(PREM, u64::MAX, A) }],
        outputs: vec![out(COLL, 0, A), out(PREM, 0, A), out(SETL, 1, A), out(COLL, 1, 9), out(PREM, u64::MAX, 9)],
        ..Default::default()
    };
    spend.tx(tx).accepts();
}

#[test]
fn swap_zero_multiplier() {
    let w = "Left((0, false))";
    let tx = |s: u64| Tx {
        inputs: vec![inp(COLL, 0, A), Input { txid: [7; 32], ..inp(PREM, 0, A) }],
        outputs: vec![out(SETL, s, A), out(COLL, 0, 9), out(PREM, 0, 9)],
        ..Default::default()
    };
    base(0, 3, 1000).witness("SELECTOR", w).tx(tx(0)).accepts();
    base(0, 3, 1000).witness("SELECTOR", w).tx(tx(5)).rejects();
}

#[test]
fn swap_confidential_recipient_amount_rejects() {
    fn conf(tx: &mut common_elements::Transaction, _u: &mut Vec<common_elements::ElementsUtxo>) {
        let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
        let point = |p: &str| hex::decode(format!("{p}{x}")).unwrap();
        tx.output[3].value = common_elements::confidential::Value::from_commitment(&point("08")).unwrap();
    }
    swap(5, true).tx(Tx { edit: Some(conf), ..change_tx() }).rejects();
}

use simplex::simplicityhl::elements as common_elements_mod;
mod common_elements {
    pub use super::common_elements_mod::*;
    pub use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;
}

// ---------- withdrawal ----------

fn withdraw_tx() -> Tx {
    Tx {
        inputs: vec![inp(SETL, 777, A)],
        outputs: vec![out(SETL, 777, 0x80)],
        ..Default::default()
    }
}

#[test]
fn withdraw_accepts() {
    withdraw().tx(withdraw_tx()).accepts();
    // extra inputs/outputs and arbitrary time/versions are not restricted
    let mut tx = withdraw_tx();
    tx.inputs.push(Input { txid: [9; 32], ..Default::default() });
    tx.outputs.push(Output::fee(5));
    tx.version = 1;
    tx.locktime = 3;
    withdraw().tx(tx).accepts();
}

#[test]
fn withdraw_rejects() {
    withdraw().witness("USER_SIGHASH_ALL", "@SIG2").tx(withdraw_tx()).rejects();
    withdraw().witness("USER_SIGHASH_ALL", "@INVALID").tx(withdraw_tx()).rejects();
    // signature covers outputs
    withdraw().signed_tx(withdraw_tx()).tx(with_out(withdraw_tx(), 0, out(SETL, 777, 0x81))).rejects();
    withdraw().tx(Tx { inputs: vec![inp(COLL, 777, A)], ..withdraw_tx() }).rejects();
    withdraw().tx(with_out(withdraw_tx(), 0, out(SETL, 776, 0x80))).rejects();
    withdraw().tx(with_out(withdraw_tx(), 0, out(OTHER, 777, 0x80))).rejects();
    withdraw().tx(Tx { outputs: vec![], ..withdraw_tx() }).rejects();
    // not at index 0
    let tx = Tx { index: 1, inputs: vec![inp(SETL, 777, A), inp(SETL, 777, A)], ..withdraw_tx() };
    withdraw().tx(tx).rejects();
}

// ---------- expiry reclaim ----------

fn reclaim_tx() -> Tx {
    Tx {
        locktime: EXP,
        inputs: vec![inp(COLL, 100, A), Input { txid: [7; 32], ..inp(PREM, 300, A) }],
        outputs: vec![out(COLL, 100, 0x90), out(PREM, 300, 0x91)],
        ..Default::default()
    }
}

#[test]
fn reclaim_accepts() {
    reclaim().tx(reclaim_tx()).accepts();
    reclaim().tx(Tx { locktime: EXP + 5000, ..reclaim_tx() }).accepts();
    reclaim().tx(Tx { index: 1, ..reclaim_tx() }).accepts();
    // extra output, different version
    let mut tx = reclaim_tx();
    tx.outputs.push(Output::fee(1));
    tx.version = 1;
    reclaim().tx(tx).accepts();
}

#[test]
fn reclaim_time_checks() {
    reclaim().tx(Tx { locktime: EXP - 1, ..reclaim_tx() }).rejects();
    reclaim().tx(Tx { locktime: 0, ..reclaim_tx() }).rejects();
    // a height-domain locktime gives effective lock time 0
    reclaim().tx(Tx { locktime: 499_999_999, ..reclaim_tx() }).rejects();
    // small expiry: any time-domain locktime satisfies, height-domain does not
    let r = base(10, 3, 1000).witness("SELECTOR", "Right(Right(()))");
    r.tx(Tx { locktime: 1000, ..reclaim_tx() }).rejects();
    let r = base(10, 3, 1000).witness("SELECTOR", "Right(Right(()))");
    r.tx(Tx { locktime: 500_000_000, ..reclaim_tx() }).accepts();
    // zero expiry: no nonfinal/domain requirement
    let r = base(10, 3, 0).witness("SELECTOR", "Right(Right(()))");
    r.tx(Tx { locktime: 0, ..reclaim_tx() }).accepts();
    // all-final sequences make the lock ineffective
    let mut tx = reclaim_tx();
    for i in tx.inputs.iter_mut() {
        i.sequence = 0xffff_ffff;
    }
    reclaim().tx(tx).rejects();
}

#[test]
fn reclaim_rejects() {
    reclaim().witness("USER_SIGHASH_ALL", "@SIG2").tx(reclaim_tx()).rejects();
    reclaim().witness("USER_SIGHASH_ALL", "@INVALID").tx(reclaim_tx()).rejects();
    reclaim().tx(with_out(reclaim_tx(), 0, out(COLL, 99, 0x90))).rejects();
    reclaim().tx(with_out(reclaim_tx(), 0, out(OTHER, 100, 0x90))).rejects();
    reclaim().tx(with_out(reclaim_tx(), 1, out(PREM, 299, 0x91))).rejects();
    reclaim().tx(with_out(reclaim_tx(), 1, out(COLL, 300, 0x91))).rejects();
    let mut tx = reclaim_tx();
    tx.inputs[1].script = vec![0x53];
    reclaim().tx(tx).rejects();
    let mut tx = reclaim_tx();
    tx.inputs[0].asset = SETL;
    reclaim().tx(tx).rejects();
    let mut tx = reclaim_tx();
    tx.inputs[1].asset = COLL;
    reclaim().tx(tx).rejects();
    reclaim().tx(Tx { index: 2, inputs: vec![inp(COLL, 100, A), inp(PREM, 300, A), inp(PREM, 1, A)], ..reclaim_tx() }).rejects();
}
