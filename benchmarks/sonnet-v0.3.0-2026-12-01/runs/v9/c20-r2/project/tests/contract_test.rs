mod common;
use common::{Input, Output, Spend, Tx};
use simplex::simplicityhl::elements::{Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;
use simplex_contract::artifacts::contract::ContractProgram;

const COLL: [u8; 32] = [0xc0; 32];
const PREM: [u8; 32] = [0xd0; 32];
const SETT: [u8; 32] = [0xe0; 32];
const OTHER: [u8; 32] = [0x77; 32];
const EXPIRY: u32 = 500_000_100;
const COVENANT: [u8; 1] = [0x51];

fn hex32(b: [u8; 32]) -> String {
    format!("0x{}", hex::encode(b))
}

fn base<'a>() -> Spend<'a> {
    Spend::new(ContractProgram::SOURCE)
        .param("COLLATERAL_ASSET_ID", &hex32(COLL))
        .param("PREMIUM_ASSET_ID", &hex32(PREM))
        .param("SETTLEMENT_ASSET_ID", &hex32(SETT))
        .param("COLLATERAL_PER_CONTRACT", "10")
        .param("PREMIUM_PER_COLLATERAL", "3")
        .param("EXPIRY_TIME", &EXPIRY.to_string())
        .param("USER_PUBKEY", "@PK1")
}

fn inp(asset: [u8; 32], amount: u64) -> Input {
    Input { asset, amount, script: COVENANT.to_vec(), ..Default::default() }
}
fn out(asset: [u8; 32], amount: u64, script: &[u8]) -> Output {
    Output { asset, amount, script: script.to_vec() }
}

// ---------------- swap ----------------

fn swap<'a>(c: u64, change: bool) -> Spend<'a> {
    base()
        .witness("SELECTOR", &format!("Left(({c}, {change}))"))
        .witness("USER_SIGHASH_ALL", "@INVALID")
}

/// c_available = 1000, p_available = 3000, swap c = 100 (p = 300, s = 1000) with change.
fn swap_change_tx() -> Tx {
    Tx {
        inputs: vec![inp(COLL, 1000), Input { txid: [0x0b; 32], ..inp(PREM, 3000) }],
        outputs: vec![
            out(COLL, 900, &COVENANT),
            out(PREM, 2700, &COVENANT),
            out(SETT, 1000, &COVENANT),
            out(COLL, 100, &[0x53]),
            out(PREM, 300, &[0x54]),
            Output::fee(1_000),
        ],
        ..Default::default()
    }
}

/// Full swap without change: c = 1000, p = 3000, s = 10000.
fn swap_full_tx() -> Tx {
    Tx {
        inputs: vec![inp(COLL, 1000), Input { txid: [0x0b; 32], ..inp(PREM, 3000) }],
        outputs: vec![
            out(SETT, 10_000, &COVENANT),
            out(COLL, 1000, &[0x53]),
            out(PREM, 3000, &[0x54]),
            Output::fee(1_000),
        ],
        ..Default::default()
    }
}

#[test]
fn swap_with_change_accepts_at_both_reserve_inputs() {
    swap(100, true).tx(swap_change_tx()).accepts();
    swap(100, true).tx(Tx { index: 1, ..swap_change_tx() }).accepts();
}

#[test]
fn swap_without_change_accepts() {
    swap(1000, false).tx(swap_full_tx()).accepts();
    swap(1000, false).tx(Tx { index: 1, ..swap_full_tx() }).accepts();
}

#[test]
fn swap_needs_no_signature_and_no_time_restriction() {
    // @INVALID is used throughout; also any valid-looking sig and after expiry.
    swap(100, true).witness("USER_SIGHASH_ALL", "@SIG2").tx(swap_change_tx()).accepts();
    swap(100, true).tx(Tx { locktime: EXPIRY + 1000, ..swap_change_tx() }).accepts();
    swap(100, true).tx(Tx { locktime: 10, ..swap_change_tx() }).accepts();
}

#[test]
fn swap_with_zero_change_accepts() {
    let mut tx = swap_change_tx();
    tx.outputs[0].amount = 0;
    tx.outputs[1].amount = 0;
    tx.outputs[2].amount = 10_000;
    tx.outputs[3].amount = 1000;
    tx.outputs[4].amount = 3000;
    swap(1000, true).tx(tx).accepts();
}

#[test]
fn swap_does_not_compare_input_asset_ids() {
    let mut tx = swap_change_tx();
    tx.inputs[0].asset = OTHER;
    tx.inputs[1].asset = SETT;
    swap(100, true).tx(tx).accepts();
}

#[test]
fn swap_recipient_scripts_unconstrained_and_extra_outputs_allowed() {
    let mut tx = swap_change_tx();
    tx.outputs[3].script = COVENANT.to_vec();
    tx.outputs[4].script = vec![0x6a];
    tx.outputs.push(out(OTHER, 5, &[0x55]));
    swap(100, true).tx(tx).accepts();
}

#[test]
fn swap_rejects_current_index_2() {
    let mut tx = swap_change_tx();
    tx.inputs.push(Input { txid: [0x0c; 32], ..inp(COLL, 5) });
    swap(100, true).tx(tx.clone()).accepts();
    swap(100, true).tx(Tx { index: 2, ..tx }).rejects();
}

#[test]
fn swap_rejects_reserve_script_mismatch() {
    let mut tx = swap_change_tx();
    tx.inputs[1].script = vec![0x52];
    swap(100, true).tx(tx).rejects();
}

#[test]
fn swap_rejects_missing_second_input() {
    let mut tx = swap_change_tx();
    tx.inputs.truncate(1);
    swap(100, true).tx(tx).rejects();
}

fn confidential_input0(tx: &mut Transaction, utxos: &mut Vec<ElementsUtxo>) {
    let _ = tx;
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let point = hex::decode(format!("08{x}")).unwrap();
    utxos[0].value = confidential::Value::from_commitment(&point).unwrap();
}

fn confidential_settlement_output2(tx: &mut Transaction, _utxos: &mut Vec<ElementsUtxo>) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let point = hex::decode(format!("08{x}")).unwrap();
    tx.output[2].value = confidential::Value::from_commitment(&point).unwrap();
}

#[test]
fn swap_rejects_confidential_amounts() {
    swap(100, true).tx(Tx { edit: Some(confidential_input0), ..swap_change_tx() }).rejects();
    swap(100, true).tx(Tx { edit: Some(confidential_settlement_output2), ..swap_change_tx() }).rejects();
}

#[test]
fn swap_change_rejects_borrow() {
    // c greater than c_available.
    let mut tx = swap_change_tx();
    tx.inputs[0].amount = 99;
    tx.outputs[0].amount = 0;
    swap(100, true).tx(tx).rejects();
    // p greater than p_available.
    let mut tx = swap_change_tx();
    tx.inputs[1].amount = 299;
    tx.outputs[1].amount = 0;
    swap(100, true).tx(tx).rejects();
}

#[test]
fn swap_change_outputs_are_bound() {
    let cases: Vec<fn(&mut Tx)> = vec![
        |t| t.outputs[0].amount = 901,
        |t| t.outputs[0].asset = PREM,
        |t| t.outputs[0].script = vec![0x53],
        |t| t.outputs[1].amount = 2699,
        |t| t.outputs[1].asset = COLL,
        |t| t.outputs[1].script = vec![0x53],
    ];
    for f in cases {
        let mut tx = swap_change_tx();
        f(&mut tx);
        swap(100, true).tx(tx).rejects();
    }
}

#[test]
fn swap_settlement_output_is_bound() {
    let cases: Vec<fn(&mut Tx)> = vec![
        |t| t.outputs[2].amount = 1001,  // remainder
        |t| t.outputs[2].amount = 1010,  // wrong quotient
        |t| t.outputs[2].amount = 990,   // wrong quotient
        |t| t.outputs[2].asset = COLL,
        |t| t.outputs[2].script = vec![0x53],
    ];
    for f in cases {
        let mut tx = swap_change_tx();
        f(&mut tx);
        swap(100, true).tx(tx).rejects();
    }
}

#[test]
fn swap_recipient_outputs_are_bound() {
    let cases: Vec<fn(&mut Tx)> = vec![
        |t| t.outputs[3].amount = 99,
        |t| t.outputs[3].asset = PREM,
        |t| t.outputs[4].amount = 301,
        |t| t.outputs[4].asset = COLL,
        |t| { t.outputs.truncate(4); },
    ];
    for f in cases {
        let mut tx = swap_change_tx();
        f(&mut tx);
        swap(100, true).tx(tx).rejects();
    }
}

#[test]
fn swap_without_change_requires_full_amounts() {
    // c below c_available.
    let mut tx = swap_full_tx();
    tx.outputs[0].amount = 9_990;
    tx.outputs[1].amount = 999;
    tx.outputs[2].amount = 2_997;
    swap(999, false).tx(tx).rejects();
    // p differs from p_available.
    let mut tx = swap_full_tx();
    tx.inputs[1].amount = 3001;
    swap(1000, false).tx(tx).rejects();
    // Flag false with change-layout outputs uses indices 0/1/2.
    swap(100, false).tx(swap_change_tx()).rejects();
    // Flag true with no-change layout.
    swap(1000, true).tx(swap_full_tx()).rejects();
}

#[test]
fn swap_rejects_overflowing_premium_product() {
    // c = 2^62, rate 4: product 2^64 has low limb 0. Wrapping would accept.
    let c: u64 = 1 << 62;
    let tx = Tx {
        inputs: vec![inp(COLL, c), Input { txid: [0x0b; 32], ..inp(PREM, 0) }],
        outputs: vec![out(SETT, c, &COVENANT), out(COLL, c, &[0x53]), out(PREM, 0, &[0x54])],
        ..Default::default()
    };
    let s = |ppc: &str| {
        base()
            .param("COLLATERAL_PER_CONTRACT", "1")
            .param("PREMIUM_PER_COLLATERAL", ppc)
            .witness("SELECTOR", &format!("Left(({c}, false))"))
            .witness("USER_SIGHASH_ALL", "@INVALID")
    };
    s("4").tx(tx.clone()).rejects();
    s("0").tx(tx).accepts();
}

#[test]
fn swap_zero_multiplier_requires_zero_exchange_and_settlement() {
    let tx = |s: u64| Tx {
        inputs: vec![inp(COLL, 0), Input { txid: [0x0b; 32], ..inp(PREM, 0) }],
        outputs: vec![out(SETT, s, &COVENANT), out(COLL, 0, &[0x53]), out(PREM, 0, &[0x54])],
        ..Default::default()
    };
    let sp = || swap(0, false).param("COLLATERAL_PER_CONTRACT", "0");
    sp().tx(tx(0)).accepts();
    sp().tx(tx(5)).rejects();
}

// ---------------- settlement withdrawal ----------------

fn withdraw<'a>() -> Spend<'a> {
    base().witness("SELECTOR", "Right(Left(()))").witness("USER_SIGHASH_ALL", "@SIG1")
}

fn withdraw_tx() -> Tx {
    Tx {
        inputs: vec![inp(SETT, 1000)],
        outputs: vec![out(SETT, 1000, &[0x99]), Output::fee(1_000)],
        ..Default::default()
    }
}

#[test]
fn withdrawal_accepts() {
    withdraw().tx(withdraw_tx()).accepts();
    // Other settlement UTXOs at the covenant need not be consumed; extra inputs allowed.
    let mut tx = withdraw_tx();
    tx.inputs.push(Input { txid: [0x0d; 32], ..inp(COLL, 7) });
    withdraw().tx(tx).accepts();
    // No time check.
    withdraw().tx(Tx { locktime: 5, ..withdraw_tx() }).accepts();
}

#[test]
fn withdrawal_requires_user_signature() {
    withdraw().witness("USER_SIGHASH_ALL", "@SIG2").tx(withdraw_tx()).rejects();
    withdraw().witness("USER_SIGHASH_ALL", "@INVALID").tx(withdraw_tx()).rejects();
    let mut changed = withdraw_tx();
    changed.outputs[0].script = vec![0x98];
    withdraw().signed_tx(withdraw_tx()).tx(changed).rejects();
}

#[test]
fn withdrawal_rejects_wrong_index_asset_or_amount() {
    let mut tx = withdraw_tx();
    tx.inputs.push(Input { txid: [0x0d; 32], ..inp(SETT, 1000) });
    withdraw().tx(Tx { index: 1, ..tx }).rejects();

    let cases: Vec<fn(&mut Tx)> = vec![
        |t| t.inputs[0].asset = COLL,
        |t| t.outputs[0].asset = COLL,
        |t| t.outputs[0].amount = 999,
        |t| t.outputs[0].amount = 1001,
        |t| { t.outputs.clear(); },
    ];
    for f in cases {
        let mut tx = withdraw_tx();
        f(&mut tx);
        withdraw().tx(tx).rejects();
    }
}

// ---------------- expiry reclaim ----------------

fn reclaim<'a>() -> Spend<'a> {
    base().witness("SELECTOR", "Right(Right(()))").witness("USER_SIGHASH_ALL", "@SIG1")
}

fn reclaim_tx() -> Tx {
    Tx {
        locktime: EXPIRY,
        inputs: vec![inp(COLL, 1000), Input { txid: [0x0b; 32], ..inp(PREM, 1234) }],
        outputs: vec![out(COLL, 1000, &[0x61]), out(PREM, 1234, &[0x62]), Output::fee(1_000)],
        ..Default::default()
    }
}

#[test]
fn reclaim_accepts_at_expiry_at_both_inputs() {
    reclaim().tx(reclaim_tx()).accepts();
    reclaim().tx(Tx { index: 1, ..reclaim_tx() }).accepts();
    reclaim().tx(Tx { locktime: EXPIRY + 1, ..reclaim_tx() }).accepts();
}

#[test]
fn reclaim_rejects_before_expiry_or_without_lock() {
    reclaim().tx(Tx { locktime: EXPIRY - 1, ..reclaim_tx() }).rejects();
    reclaim().tx(Tx { locktime: 1000, ..reclaim_tx() }).rejects();
    let mut tx = reclaim_tx();
    for i in tx.inputs.iter_mut() {
        i.sequence = 0xffff_ffff;
    }
    reclaim().tx(tx).rejects();
}

#[test]
fn reclaim_requires_user_signature() {
    reclaim().witness("USER_SIGHASH_ALL", "@SIG2").tx(reclaim_tx()).rejects();
    reclaim().witness("USER_SIGHASH_ALL", "@INVALID").tx(reclaim_tx()).rejects();
    let mut changed = reclaim_tx();
    changed.outputs[0].script = vec![0x63];
    reclaim().signed_tx(reclaim_tx()).tx(changed).rejects();
}

#[test]
fn reclaim_rejects_bad_structure() {
    let mut tx = reclaim_tx();
    tx.inputs.push(Input { txid: [0x0c; 32], ..inp(COLL, 5) });
    reclaim().tx(tx.clone()).accepts();
    reclaim().tx(Tx { index: 2, ..tx }).rejects();

    let cases: Vec<fn(&mut Tx)> = vec![
        |t| t.inputs[1].script = vec![0x52],
        |t| t.inputs[0].asset = PREM,
        |t| t.inputs[1].asset = COLL,
        |t| t.outputs[0].amount = 999,
        |t| t.outputs[0].asset = PREM,
        |t| t.outputs[1].amount = 1235,
        |t| t.outputs[1].asset = COLL,
        |t| { t.inputs.truncate(1); },
    ];
    for f in cases {
        let mut tx = reclaim_tx();
        f(&mut tx);
        reclaim().tx(tx).rejects();
    }
}

#[test]
fn reclaim_has_no_ratio_check() {
    let mut tx = reclaim_tx();
    tx.inputs[1].amount = 1;
    tx.outputs[1].amount = 1;
    reclaim().tx(tx).accepts();
}

#[test]
fn signature_alone_does_not_authorize_swap_layout_mismatch() {
    // A valid user signature does not bypass the swap checks.
    let mut tx = swap_change_tx();
    tx.outputs[2].amount = 1;
    swap(100, true).witness("USER_SIGHASH_ALL", "@SIG1").tx(tx).rejects();
}
