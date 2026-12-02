mod common;
use common::{Input, Output, Spend, Tx};
use simplex::simplicityhl::elements::{Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");

const COLL: [u8; 32] = [0xc1; 32];
const PREM: [u8; 32] = [0xd2; 32];
const SETT: [u8; 32] = [0xe3; 32];
const RESERVE: [u8; 1] = [0x51];
const EXPIRY: u32 = 600_000_000;

fn hex32(b: [u8; 32]) -> String {
    format!("0x{}", hex::encode(b))
}

fn base(mult: u64, prem_rate: u64) -> Spend<'static> {
    Spend::new(SOURCE)
        .param("COLLATERAL_ASSET_ID", &hex32(COLL))
        .param("PREMIUM_ASSET_ID", &hex32(PREM))
        .param("SETTLEMENT_ASSET_ID", &hex32(SETT))
        .param("COLLATERAL_PER_CONTRACT", &mult.to_string())
        .param("PREMIUM_PER_COLLATERAL", &prem_rate.to_string())
        .param("EXPIRY_TIME", &EXPIRY.to_string())
        .param("USER_PUBKEY", "@PK1")
        .witness("USER_SIGHASH_ALL", "@SIG1")
}

/// Settlement per collateral = 100, premium per collateral = 5.
fn spend() -> Spend<'static> {
    base(100, 5)
}

fn inp(asset: [u8; 32], amount: u64, script: &[u8], txid: u8) -> Input {
    Input { txid: [txid; 32], asset, amount, script: script.to_vec(), ..Default::default() }
}
fn out(asset: [u8; 32], amount: u64, script: &[u8]) -> Output {
    Output { asset, amount, script: script.to_vec() }
}
fn reserves(c: u64, p: u64) -> Vec<Input> {
    vec![inp(COLL, c, &RESERVE, 1), inp(PREM, p, &RESERVE, 2)]
}

const SWAP10: &str = "Left((10, true))";
const SWAP_ALL: &str = "Left((1000, false))";
const WITHDRAW: &str = "Right(Left(()))";
const RECLAIM: &str = "Right(Right(()))";

// ---------------- swap with change ----------------

/// Reserves 1000 collateral / 5000 premium; swap c=10 -> p=50, s=1000.
fn swap_change_tx() -> Tx {
    Tx {
        inputs: reserves(1000, 5000),
        outputs: vec![
            out(COLL, 990, &RESERVE),
            out(PREM, 4950, &RESERVE),
            out(SETT, 1000, &RESERVE),
            out(COLL, 10, &[0x61]),
            out(PREM, 50, &[0x62]),
            Output::fee(1),
        ],
        ..Default::default()
    }
}

fn with_output(mut tx: Tx, i: usize, o: Output) -> Tx {
    tx.outputs[i] = o;
    tx
}

#[test]
fn swap_with_change_accepts_at_both_reserve_inputs() {
    spend().witness("SELECTOR", SWAP10).tx(swap_change_tx()).accepts();
    spend().witness("SELECTOR", SWAP10).tx(Tx { index: 1, ..swap_change_tx() }).accepts();
}

#[test]
fn swap_needs_no_signature_and_no_time() {
    spend().witness("SELECTOR", SWAP10).witness("USER_SIGHASH_ALL", "@INVALID").tx(swap_change_tx()).accepts();
    // After expiry, swap remains available.
    spend().witness("SELECTOR", SWAP10).tx(Tx { locktime: EXPIRY + 10, ..swap_change_tx() }).accepts();
}

#[test]
fn swap_does_not_check_input_assets_or_extra_io() {
    let mut tx = swap_change_tx();
    tx.inputs[0].asset = [9; 32];
    tx.inputs[1].asset = [8; 32];
    tx.inputs.push(inp([7; 32], 5, &[0x55], 3));
    tx.outputs.push(out([7; 32], 5, &[0x55]));
    spend().witness("SELECTOR", SWAP10).tx(tx).accepts();
}

#[test]
fn swap_index_must_be_0_or_1() {
    let mut tx = swap_change_tx();
    tx.inputs.push(inp(COLL, 1, &RESERVE, 3));
    tx.index = 2;
    spend().witness("SELECTOR", SWAP10).tx(tx).rejects();
}

#[test]
fn swap_requires_shared_reserve_script() {
    let mut tx = swap_change_tx();
    tx.inputs[1].script = vec![0x53];
    tx.outputs[1].script = vec![0x53];
    spend().witness("SELECTOR", SWAP10).tx(tx).rejects();
}

#[test]
fn swap_requires_input_1() {
    let mut tx = swap_change_tx();
    tx.inputs.truncate(1);
    spend().witness("SELECTOR", SWAP10).tx(tx).rejects();
}

#[test]
fn swap_change_outputs_are_bound() {
    let s = || spend().witness("SELECTOR", SWAP10);
    s().tx(with_output(swap_change_tx(), 0, out(COLL, 990, &[0x60]))).rejects();
    s().tx(with_output(swap_change_tx(), 0, out(COLL, 989, &RESERVE))).rejects();
    s().tx(with_output(swap_change_tx(), 0, out(PREM, 990, &RESERVE))).rejects();
    s().tx(with_output(swap_change_tx(), 1, out(PREM, 4950, &[0x60]))).rejects();
    s().tx(with_output(swap_change_tx(), 1, out(PREM, 4951, &RESERVE))).rejects();
    s().tx(with_output(swap_change_tx(), 1, out(COLL, 4950, &RESERVE))).rejects();
}

#[test]
fn swap_settlement_output_is_bound() {
    let s = || spend().witness("SELECTOR", SWAP10);
    s().tx(with_output(swap_change_tx(), 2, out(SETT, 1000, &[0x60]))).rejects();
    s().tx(with_output(swap_change_tx(), 2, out(COLL, 1000, &RESERVE))).rejects();
    s().tx(with_output(swap_change_tx(), 2, out(SETT, 1001, &RESERVE))).rejects(); // remainder 1
    s().tx(with_output(swap_change_tx(), 2, out(SETT, 1100, &RESERVE))).rejects(); // quotient 11
    s().tx(with_output(swap_change_tx(), 2, out(SETT, 900, &RESERVE))).rejects();
}

#[test]
fn swap_recipient_outputs_are_bound() {
    let s = || spend().witness("SELECTOR", SWAP10);
    s().tx(with_output(swap_change_tx(), 3, out(COLL, 9, &[0x61]))).rejects();
    s().tx(with_output(swap_change_tx(), 3, out(PREM, 10, &[0x61]))).rejects();
    s().tx(with_output(swap_change_tx(), 4, out(PREM, 49, &[0x62]))).rejects();
    s().tx(with_output(swap_change_tx(), 4, out(COLL, 50, &[0x62]))).rejects();
    // Recipient scripts are unconstrained.
    let tx = with_output(with_output(swap_change_tx(), 3, out(COLL, 10, &RESERVE)), 4, out(PREM, 50, &[0x77, 0x78]));
    s().tx(tx).accepts();
}

#[test]
fn swap_change_borrow_rejects_zero_change_allowed() {
    // c=1001 > 1000 available.
    let tx = Tx {
        inputs: reserves(1000, 10_000),
        outputs: vec![
            out(COLL, 0, &RESERVE),
            out(PREM, 4995, &RESERVE),
            out(SETT, 100_100, &RESERVE),
            out(COLL, 1001, &[0x61]),
            out(PREM, 5005, &[0x62]),
        ],
        ..Default::default()
    };
    spend().witness("SELECTOR", "Left((1001, true))").tx(tx).rejects();
    // Premium borrow: p=5000 > 4999 available.
    let tx = Tx {
        inputs: reserves(1000, 4999),
        outputs: vec![
            out(COLL, 0, &RESERVE),
            out(PREM, 0, &RESERVE),
            out(SETT, 100_000, &RESERVE),
            out(COLL, 1000, &[0x61]),
            out(PREM, 5000, &[0x62]),
        ],
        ..Default::default()
    };
    spend().witness("SELECTOR", "Left((1000, true))").tx(tx).rejects();
    // Zero change in both reserves is allowed.
    let tx = Tx {
        inputs: reserves(1000, 5000),
        outputs: vec![
            out(COLL, 0, &RESERVE),
            out(PREM, 0, &RESERVE),
            out(SETT, 100_000, &RESERVE),
            out(COLL, 1000, &[0x61]),
            out(PREM, 5000, &[0x62]),
        ],
        ..Default::default()
    };
    spend().witness("SELECTOR", "Left((1000, true))").tx(tx).accepts();
}

// ---------------- swap without change ----------------

fn swap_all_tx() -> Tx {
    Tx {
        inputs: reserves(1000, 5000),
        outputs: vec![
            out(SETT, 100_000, &RESERVE),
            out(COLL, 1000, &[0x61]),
            out(PREM, 5000, &[0x62]),
            Output::fee(1),
        ],
        ..Default::default()
    }
}

#[test]
fn swap_without_change_accepts() {
    spend().witness("SELECTOR", SWAP_ALL).tx(swap_all_tx()).accepts();
    spend().witness("SELECTOR", SWAP_ALL).tx(Tx { index: 1, ..swap_all_tx() }).accepts();
}

#[test]
fn swap_without_change_requires_full_amounts() {
    // c != c_available
    let tx = Tx {
        inputs: reserves(1001, 5000),
        ..swap_all_tx()
    };
    spend().witness("SELECTOR", SWAP_ALL).tx(tx).rejects();
    // p != p_available
    let tx = Tx { inputs: reserves(1000, 5001), ..swap_all_tx() };
    spend().witness("SELECTOR", SWAP_ALL).tx(tx).rejects();
    // Wrong layout (change layout used with change=false)
    spend().witness("SELECTOR", "Left((10, false))").tx(swap_change_tx()).rejects();
    // Settlement output bound at index 0
    spend().witness("SELECTOR", SWAP_ALL).tx(with_output(swap_all_tx(), 0, out(SETT, 100_000, &[0x60]))).rejects();
    spend().witness("SELECTOR", SWAP_ALL).tx(with_output(swap_all_tx(), 1, out(COLL, 999, &[0x61]))).rejects();
    spend().witness("SELECTOR", SWAP_ALL).tx(with_output(swap_all_tx(), 2, out(PREM, 4999, &[0x62]))).rejects();
}

#[test]
fn premium_product_overflow_rejects() {
    // PREMIUM_PER_COLLATERAL = 2^63, c = 2: product 2^64 wraps to 0 in the low limb.
    let tx = Tx {
        inputs: reserves(2, 0),
        outputs: vec![out(SETT, 200, &RESERVE), out(COLL, 2, &[0x61]), out(PREM, 0, &[0x62])],
        ..Default::default()
    };
    base(100, 1u64 << 63).witness("SELECTOR", "Left((2, false))").tx(tx.clone()).rejects();
    // Control: c = 1 does not overflow (p = 2^63).
    let ok = Tx {
        inputs: reserves(1, 1u64 << 63),
        outputs: vec![out(SETT, 100, &RESERVE), out(COLL, 1, &[0x61]), out(PREM, 1u64 << 63, &[0x62])],
        ..Default::default()
    };
    base(100, 1u64 << 63).witness("SELECTOR", "Left((1, false))").tx(ok).accepts();
}

#[test]
fn zero_multiplier_requires_zero_swap() {
    let tx = |s: u64| Tx {
        inputs: reserves(0, 0),
        outputs: vec![out(SETT, s, &RESERVE), out(COLL, 0, &[0x61]), out(PREM, 0, &[0x62])],
        ..Default::default()
    };
    base(0, 5).witness("SELECTOR", "Left((0, false))").tx(tx(0)).accepts();
    base(0, 5).witness("SELECTOR", "Left((0, false))").tx(tx(5)).rejects();
}

fn confidential_output_0(tx: &mut Transaction, _utxos: &mut Vec<ElementsUtxo>) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let point = |prefix: &str| hex::decode(format!("{prefix}{x}")).unwrap();
    tx.output[0].value = confidential::Value::from_commitment(&point("08")).unwrap();
}

fn confidential_input_1(_tx: &mut Transaction, utxos: &mut Vec<ElementsUtxo>) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let point = |prefix: &str| hex::decode(format!("{prefix}{x}")).unwrap();
    utxos[1].value = confidential::Value::from_commitment(&point("08")).unwrap();
}

#[test]
fn confidential_amounts_reject() {
    spend().witness("SELECTOR", SWAP_ALL).tx(Tx { edit: Some(confidential_output_0), ..swap_all_tx() }).rejects();
    spend().witness("SELECTOR", SWAP_ALL).tx(Tx { edit: Some(confidential_input_1), ..swap_all_tx() }).rejects();
    spend().witness("SELECTOR", WITHDRAW).tx(Tx { edit: Some(confidential_output_0), ..withdraw_tx() }).rejects();
}

// ---------------- settlement withdrawal ----------------

fn withdraw_tx() -> Tx {
    Tx {
        inputs: vec![inp(SETT, 1000, &RESERVE, 1)],
        outputs: vec![out(SETT, 1000, &[0x61]), Output::fee(0)],
        ..Default::default()
    }
}

#[test]
fn withdraw_accepts() {
    spend().witness("SELECTOR", WITHDRAW).tx(withdraw_tx()).accepts();
    // Other inputs and any output script allowed; no time check.
    let mut tx = withdraw_tx();
    tx.inputs.push(inp(SETT, 7, &RESERVE, 2));
    tx.outputs[0].script = RESERVE.to_vec();
    tx.locktime = 0;
    spend().witness("SELECTOR", WITHDRAW).tx(tx).accepts();
}

#[test]
fn withdraw_requires_signature() {
    spend().witness("SELECTOR", WITHDRAW).witness("USER_SIGHASH_ALL", "@SIG2").tx(withdraw_tx()).rejects();
    spend().witness("SELECTOR", WITHDRAW).witness("USER_SIGHASH_ALL", "@INVALID").tx(withdraw_tx()).rejects();
    let changed = with_output(withdraw_tx(), 0, out(SETT, 1000, &[0x66]));
    spend().witness("SELECTOR", WITHDRAW).signed_tx(withdraw_tx()).tx(changed).rejects();
}

#[test]
fn withdraw_rules() {
    let mut tx = withdraw_tx();
    tx.inputs.insert(0, inp(SETT, 1, &RESERVE, 2));
    tx.index = 1;
    spend().witness("SELECTOR", WITHDRAW).tx(tx).rejects(); // index 1
    let mut tx = withdraw_tx();
    tx.inputs[0].asset = COLL;
    spend().witness("SELECTOR", WITHDRAW).tx(tx).rejects(); // input asset
    spend().witness("SELECTOR", WITHDRAW).tx(with_output(withdraw_tx(), 0, out(SETT, 999, &[0x61]))).rejects();
    spend().witness("SELECTOR", WITHDRAW).tx(with_output(withdraw_tx(), 0, out(PREM, 1000, &[0x61]))).rejects();
}

// ---------------- expiry reclaim ----------------

fn reclaim_tx() -> Tx {
    Tx {
        locktime: EXPIRY,
        inputs: reserves(1000, 5000),
        outputs: vec![out(COLL, 1000, &[0x61]), out(PREM, 5000, &[0x62]), Output::fee(0)],
        ..Default::default()
    }
}

#[test]
fn reclaim_accepts_at_boundary_and_both_inputs() {
    spend().witness("SELECTOR", RECLAIM).tx(reclaim_tx()).accepts();
    spend().witness("SELECTOR", RECLAIM).tx(Tx { index: 1, ..reclaim_tx() }).accepts();
    // No ratio check between c and p.
    spend().witness("SELECTOR", RECLAIM)
        .tx(Tx { inputs: reserves(3, 7), outputs: vec![out(COLL, 3, &[0x61]), out(PREM, 7, &[0x62])], ..reclaim_tx() })
        .accepts();
}

#[test]
fn reclaim_time_lock() {
    spend().witness("SELECTOR", RECLAIM).tx(Tx { locktime: EXPIRY - 1, ..reclaim_tx() }).rejects();
    spend().witness("SELECTOR", RECLAIM).tx(Tx { locktime: 1000, ..reclaim_tx() }).rejects(); // height lock
    let mut tx = reclaim_tx();
    tx.inputs[0].sequence = 0xffff_ffff;
    tx.inputs[1].sequence = 0xffff_ffff;
    spend().witness("SELECTOR", RECLAIM).tx(tx).rejects(); // final sequences: effective lock 0
}

#[test]
fn reclaim_requires_signature() {
    spend().witness("SELECTOR", RECLAIM).witness("USER_SIGHASH_ALL", "@SIG2").tx(reclaim_tx()).rejects();
    spend().witness("SELECTOR", RECLAIM).witness("USER_SIGHASH_ALL", "@INVALID").tx(reclaim_tx()).rejects();
}

#[test]
fn reclaim_rules() {
    let s = || spend().witness("SELECTOR", RECLAIM);
    let mut tx = reclaim_tx();
    tx.inputs.push(inp(COLL, 1, &RESERVE, 3));
    tx.index = 2;
    s().tx(tx).rejects();
    let mut tx = reclaim_tx();
    tx.inputs[1].script = vec![0x53];
    s().tx(tx).rejects();
    let mut tx = reclaim_tx();
    tx.inputs[0].asset = PREM;
    s().tx(tx).rejects();
    let mut tx = reclaim_tx();
    tx.inputs[1].asset = COLL;
    s().tx(tx).rejects();
    s().tx(with_output(reclaim_tx(), 0, out(COLL, 999, &[0x61]))).rejects();
    s().tx(with_output(reclaim_tx(), 0, out(SETT, 1000, &[0x61]))).rejects();
    s().tx(with_output(reclaim_tx(), 1, out(PREM, 4999, &[0x62]))).rejects();
    s().tx(with_output(reclaim_tx(), 1, out(COLL, 5000, &[0x62]))).rejects();
}
