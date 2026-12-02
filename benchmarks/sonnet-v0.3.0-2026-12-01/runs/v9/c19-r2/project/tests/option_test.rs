mod common;
use common::{Input, Output, Spend, Tx};
use simplex::simplicityhl::elements::{
    AssetId, Transaction, confidential,
    confidential::{AssetBlindingFactor, ValueBlindingFactor},
    secp256k1_zkp::Secp256k1,
};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");

const START: u32 = 600_000_000;
const EXPIRY: u32 = 700_000_000;
const COLLATERAL: [u8; 32] = [0xc0; 32];
const SETTLEMENT: [u8; 32] = [0x5e; 32];
const OPTION: [u8; 32] = [0xa1; 32];
const GRANTOR: [u8; 32] = [0xa2; 32];
const OPTION_TOKEN: [u8; 32] = [0xb1; 32];
const GRANTOR_TOKEN: [u8; 32] = [0xb2; 32];
const CPC: u64 = 1000;
const SPC: u64 = 500;

const COV: [u8; 1] = [0x51];
const BURN: [u8; 1] = [0x6a];

fn h(b: [u8; 32]) -> String {
    format!("0x{}", hex::encode(b))
}
fn scalar(last: u8) -> [u8; 32] {
    let mut s = [0u8; 32];
    s[31] = last;
    s
}

fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
        .param("START_TIME", &START.to_string())
        .param("EXPIRY_TIME", &EXPIRY.to_string())
        .param("COLLATERAL_ASSET", &h(COLLATERAL))
        .param("SETTLEMENT_ASSET", &h(SETTLEMENT))
        .param("OPTION_ASSET", &h(OPTION))
        .param("GRANTOR_ASSET", &h(GRANTOR))
        .param("OPTION_REISSUANCE_TOKEN", &h(OPTION_TOKEN))
        .param("GRANTOR_REISSUANCE_TOKEN", &h(GRANTOR_TOKEN))
        .param("COLLATERAL_PER_CONTRACT", &CPC.to_string())
        .param("SETTLEMENT_PER_CONTRACT", &SPC.to_string())
}

fn out(asset: [u8; 32], amount: u64, script: &[u8]) -> Output {
    Output { asset, amount, script: script.to_vec() }
}
fn inp(txid: u8, asset: [u8; 32], amount: u64, script: &[u8]) -> Input {
    Input { txid: [txid; 32], asset, amount, script: script.to_vec(), ..Default::default() }
}
fn fee_input() -> Input {
    inp(0x0f, [1; 32], 50_000, &[0x00, 0x14])
}

// ---------------------------------------------------------------- exact_ratio helper

fn ratio(a: u64, b: u64, n: u64) -> Spend<'static> {
    Spend::new(&format!(
        "use crate::lib::math::exact_ratio; fn main() {{ exact_ratio({a}, {b}, {n}); }}"
    ))
}

#[test]
fn exact_ratio_semantics() {
    ratio(6, 3, 2).accepts();
    ratio(0, 7, 0).accepts();
    ratio(7, 3, 2).rejects(); // remainder
    ratio(6, 3, 3).rejects(); // wrong quotient
    ratio(0, 0, 0).accepts(); // div_mod_64(0,0) = (0,0)
    ratio(5, 0, 0).rejects(); // (0,5): remainder
    ratio(0, 0, 1).rejects();
    ratio(u64::MAX, 1, u64::MAX).accepts();
}

// ---------------------------------------------------------------- funding

const N: u64 = 3;

fn funding_witness(settlement: u64, bf: [[u8; 32]; 8]) -> String {
    let parts: Vec<String> = bf.iter().map(|b| h(*b)).collect();
    format!("Left(Left(({settlement}, {})))", parts.join(", "))
}
fn funding_ok_witness() -> String {
    funding_witness(N * SPC, [[0; 32]; 8])
}

fn funding_tx() -> Tx {
    Tx {
        inputs: vec![
            Input { issuance: Some(N), ..inp(0x01, OPTION_TOKEN, 1, &COV) },
            Input { issuance: Some(N), ..inp(0x02, GRANTOR_TOKEN, 1, &COV) },
            fee_input(),
        ],
        outputs: vec![
            out(OPTION_TOKEN, 1, &COV),
            out(GRANTOR_TOKEN, 1, &COV),
            out(COLLATERAL, N * CPC, &COV),
            out(OPTION, N, &[0x52]),
            out(GRANTOR, N, &[0x53]),
            Output::fee(1_000),
        ],
        ..Default::default()
    }
}

fn funding() -> Spend<'static> {
    spend().witness("PATH", &funding_ok_witness())
}

#[test]
fn funding_accepts_at_index_0_and_1() {
    funding().tx(funding_tx()).accepts();
    funding().tx(Tx { index: 1, ..funding_tx() }).accepts();
}

#[test]
fn funding_rejects_other_index() {
    funding().tx(Tx { index: 2, ..funding_tx() }).rejects();
}

#[test]
fn funding_ignores_unconstrained_fields() {
    // Option/grantor payout scripts are unconstrained; extra outputs allowed; no time lock.
    let mut tx = funding_tx();
    tx.outputs[3].script = vec![0x99, 0x98];
    tx.outputs[4].script = vec![0x6a];
    tx.outputs.insert(5, out([7; 32], 5, &[0x54]));
    tx.locktime = 0;
    funding().tx(tx).accepts();
}

#[test]
fn funding_rejects_token_mismatch() {
    let mut tx = funding_tx();
    tx.inputs[0].asset = GRANTOR_TOKEN;
    funding().tx(tx).rejects();
    let mut tx = funding_tx();
    tx.inputs[1].amount = 2;
    funding().tx(tx).rejects();
    let mut tx = funding_tx();
    tx.outputs[0].amount = 2;
    funding().tx(tx).rejects();
    let mut tx = funding_tx();
    tx.outputs[1].asset = OPTION_TOKEN;
    funding().tx(tx).rejects();
}

#[test]
fn funding_rejects_script_mismatch() {
    let mut tx = funding_tx();
    tx.inputs[0].script = vec![0x55];
    funding().tx(tx).rejects();
    let mut tx = funding_tx();
    tx.inputs[1].script = vec![0x55];
    funding().tx(tx).rejects();
    // out0 = out1 required, even when each matches its input
    let mut tx = funding_tx();
    tx.inputs[1].script = vec![0x55];
    tx.outputs[1].script = vec![0x55];
    funding().tx(tx).rejects();
    let mut tx = funding_tx();
    tx.outputs[2].script = vec![0x55];
    funding().tx(tx).rejects();
}

#[test]
fn funding_rejects_issuance_problems() {
    let mut tx = funding_tx();
    tx.inputs[1].issuance = Some(N + 1);
    funding().tx(tx).rejects();
    let mut tx = funding_tx();
    tx.inputs[0].issuance = None;
    funding().tx(tx).rejects();
    let mut tx = funding_tx();
    tx.inputs[1].issuance = None;
    funding().tx(tx).rejects();
}

#[test]
fn funding_rejects_collateral_and_settlement_ratio() {
    let mut tx = funding_tx();
    tx.outputs[2].asset = SETTLEMENT;
    funding().tx(tx).rejects();
    let mut tx = funding_tx();
    tx.outputs[2].amount = N * CPC + 1;
    funding().tx(tx).rejects();
    let mut tx = funding_tx();
    tx.outputs[2].amount = (N + 1) * CPC;
    funding().tx(tx).rejects();
    spend().witness("PATH", &funding_witness(N * SPC + 1, [[0; 32]; 8])).tx(funding_tx()).rejects();
    spend().witness("PATH", &funding_witness((N + 1) * SPC, [[0; 32]; 8])).tx(funding_tx()).rejects();
}

#[test]
fn funding_rejects_option_grantor_outputs() {
    let mut tx = funding_tx();
    tx.outputs[3].amount = N + 1;
    funding().tx(tx).rejects();
    let mut tx = funding_tx();
    tx.outputs[4].asset = OPTION;
    funding().tx(tx).rejects();
    let mut tx = funding_tx();
    tx.outputs.truncate(4);
    funding().tx(tx).rejects();
}

// --- confidential reissuance tokens

fn in_abf() -> [u8; 32] { scalar(5) }
fn in_vbf() -> [u8; 32] { scalar(7) }
fn out_abf() -> [u8; 32] { scalar(11) }
fn out_vbf() -> [u8; 32] { scalar(13) }

fn commit(token: [u8; 32], abf: [u8; 32], vbf: [u8; 32]) -> (confidential::Asset, confidential::Value) {
    let secp = Secp256k1::new();
    let asset = confidential::Asset::new_confidential(
        &secp,
        AssetId::from_byte_array(token),
        AssetBlindingFactor::from_slice(&abf).unwrap(),
    );
    let generator = asset.into_asset_gen(&secp).unwrap();
    let value =
        confidential::Value::new_confidential(&secp, 1, generator, ValueBlindingFactor::from_slice(&vbf).unwrap());
    (asset, value)
}

fn flip(asset: confidential::Asset, value: confidential::Value) -> (confidential::Asset, confidential::Value) {
    let mut a = asset.commitment().unwrap().serialize();
    a[0] ^= 1;
    let mut v = value.commitment().unwrap().serialize();
    v[0] ^= 1;
    (
        confidential::Asset::from_commitment(&a).unwrap(),
        confidential::Value::from_commitment(&v).unwrap(),
    )
}

fn conf_all(tx: &mut Transaction, utxos: &mut Vec<ElementsUtxo>) {
    let (a, v) = commit(OPTION_TOKEN, in_abf(), in_vbf());
    utxos[0].asset = a;
    utxos[0].value = v;
    let (a, v) = commit(GRANTOR_TOKEN, in_abf(), in_vbf());
    utxos[1].asset = a;
    utxos[1].value = v;
    let (a, v) = commit(OPTION_TOKEN, out_abf(), out_vbf());
    tx.output[0].asset = a;
    tx.output[0].value = v;
    let (a, v) = commit(GRANTOR_TOKEN, out_abf(), out_vbf());
    tx.output[1].asset = a;
    tx.output[1].value = v;
}

fn conf_flipped(tx: &mut Transaction, utxos: &mut Vec<ElementsUtxo>) {
    conf_all(tx, utxos);
    let (a, v) = flip(utxos[0].asset, utxos[0].value);
    utxos[0].asset = a;
    utxos[0].value = v;
    let (a, v) = flip(tx.output[1].asset, tx.output[1].value);
    tx.output[1].asset = a;
    tx.output[1].value = v;
}

fn conf_wrong_token(tx: &mut Transaction, utxos: &mut Vec<ElementsUtxo>) {
    conf_all(tx, utxos);
    let (a, v) = commit(GRANTOR_TOKEN, out_abf(), out_vbf());
    tx.output[0].asset = a;
    tx.output[0].value = v;
}

fn conf_amount_two(tx: &mut Transaction, utxos: &mut Vec<ElementsUtxo>) {
    conf_all(tx, utxos);
    let secp = Secp256k1::new();
    let generator = tx.output[0].asset.into_asset_gen(&secp).unwrap();
    tx.output[0].value =
        confidential::Value::new_confidential(&secp, 2, generator, ValueBlindingFactor::from_slice(&out_vbf()).unwrap());
}

fn conf_mixed(tx: &mut Transaction, utxos: &mut Vec<ElementsUtxo>) {
    conf_all(tx, utxos);
    tx.output[0].value = confidential::Value::Explicit(1);
}

fn conf_witness() -> String {
    funding_witness(
        N * SPC,
        [in_abf(), in_vbf(), in_abf(), in_vbf(), out_abf(), out_vbf(), out_abf(), out_vbf()],
    )
}

#[test]
fn funding_accepts_confidential_tokens() {
    spend().witness("PATH", &conf_witness()).tx(Tx { edit: Some(conf_all), ..funding_tx() }).accepts();
}

#[test]
fn funding_accepts_negated_y_commitments() {
    spend().witness("PATH", &conf_witness()).tx(Tx { edit: Some(conf_flipped), ..funding_tx() }).accepts();
}

#[test]
fn funding_rejects_bad_confidential_tokens() {
    // Wrong blinding factor for the input option token.
    let w = funding_witness(
        N * SPC,
        [scalar(6), in_vbf(), in_abf(), in_vbf(), out_abf(), out_vbf(), out_abf(), out_vbf()],
    );
    spend().witness("PATH", &w).tx(Tx { edit: Some(conf_all), ..funding_tx() }).rejects();
    // Wrong value blinding factor for the output grantor token.
    let w = funding_witness(
        N * SPC,
        [in_abf(), in_vbf(), in_abf(), in_vbf(), out_abf(), out_vbf(), out_abf(), scalar(14)],
    );
    spend().witness("PATH", &w).tx(Tx { edit: Some(conf_all), ..funding_tx() }).rejects();
    // Input and output blinding factors are independent: swapping them must fail.
    let w = funding_witness(
        N * SPC,
        [out_abf(), out_vbf(), in_abf(), in_vbf(), out_abf(), out_vbf(), out_abf(), out_vbf()],
    );
    spend().witness("PATH", &w).tx(Tx { edit: Some(conf_all), ..funding_tx() }).rejects();
    spend().witness("PATH", &conf_witness()).tx(Tx { edit: Some(conf_wrong_token), ..funding_tx() }).rejects();
    spend().witness("PATH", &conf_witness()).tx(Tx { edit: Some(conf_amount_two), ..funding_tx() }).rejects();
    spend().witness("PATH", &conf_witness()).tx(Tx { edit: Some(conf_mixed), ..funding_tx() }).rejects();
}

// ---------------------------------------------------------------- withdrawal branches

fn cancellation_w(change: bool, n: u64, c: u64) -> String {
    format!("Right(Right(({change}, {n}, {c})))")
}
fn expiry_w(change: bool, n: u64, c: u64) -> String {
    format!("Right(Left(({change}, {n}, {c})))")
}
fn exercise_w(change: bool, n: u64, c: u64, s: u64) -> String {
    format!("Left(Right(Left(({change}, {n}, {c}, {s}))))")
}
fn settlement_w(change: bool, n: u64, s: u64) -> String {
    format!("Left(Right(Right(({change}, {n}, {s}))))")
}

fn payout(asset: [u8; 32], amount: u64) -> Output {
    out(asset, amount, &[0x00, 0x14, 0x77])
}

// --- cancellation

fn cancel_change_tx() -> Tx {
    Tx {
        inputs: vec![inp(0x01, COLLATERAL, 5_000, &COV), fee_input()],
        outputs: vec![
            out(COLLATERAL, 2_000, &COV),
            out(OPTION, N, &BURN),
            out(GRANTOR, N, &BURN),
            payout(COLLATERAL, 3_000),
            Output::fee(1_000),
        ],
        ..Default::default()
    }
}
fn cancel_full_tx() -> Tx {
    Tx {
        inputs: vec![inp(0x01, COLLATERAL, 3_000, &COV), fee_input()],
        outputs: vec![out(OPTION, N, &BURN), out(GRANTOR, N, &BURN), payout(COLLATERAL, 3_000), Output::fee(1_000)],
        ..Default::default()
    }
}

#[test]
fn cancellation_accepts() {
    spend().witness("PATH", &cancellation_w(true, N, 3_000)).tx(cancel_change_tx()).accepts();
    spend().witness("PATH", &cancellation_w(false, N, 3_000)).tx(cancel_full_tx()).accepts();
    // zero change allowed
    let mut tx = cancel_change_tx();
    tx.inputs[0].amount = 3_000;
    tx.outputs[0].amount = 0;
    spend().witness("PATH", &cancellation_w(true, N, 3_000)).tx(tx).accepts();
    // input asset is not compared; payout destination unconstrained; burn payload free; no time lock
    let mut tx = cancel_full_tx();
    tx.inputs[0].asset = [9; 32];
    tx.outputs[0].script = vec![0x6a, 0x01, 0xff];
    tx.outputs[2].script = vec![0x51];
    spend().witness("PATH", &cancellation_w(false, N, 3_000)).tx(tx).accepts();
}

#[test]
fn cancellation_rejects() {
    let w = cancellation_w(true, N, 3_000);
    spend().witness("PATH", &w).tx(Tx { index: 1, ..cancel_change_tx() }).rejects();
    let mut tx = cancel_change_tx();
    tx.outputs[0].script = vec![0x55];
    spend().witness("PATH", &w).tx(tx).rejects();
    let mut tx = cancel_change_tx();
    tx.outputs[0].amount = 2_001;
    spend().witness("PATH", &w).tx(tx).rejects();
    let mut tx = cancel_change_tx();
    tx.outputs[0].asset = SETTLEMENT;
    spend().witness("PATH", &w).tx(tx).rejects();
    // borrow: withdraw more than the input holds
    spend().witness("PATH", &cancellation_w(true, 6, 6_000)).tx(cancel_change_tx()).rejects();
    // ratio
    spend().witness("PATH", &cancellation_w(true, N, 3_001)).tx({
        let mut tx = cancel_change_tx();
        tx.outputs[0].amount = 1_999;
        tx
    }).rejects();
    spend().witness("PATH", &cancellation_w(true, 2, 3_000)).tx(cancel_change_tx()).rejects();
    // burns
    let mut tx = cancel_change_tx();
    tx.outputs[1].script = vec![0x52];
    spend().witness("PATH", &w).tx(tx).rejects();
    let mut tx = cancel_change_tx();
    tx.outputs[2].amount = N - 1;
    spend().witness("PATH", &w).tx(tx).rejects();
    let mut tx = cancel_change_tx();
    tx.outputs.swap(1, 2);
    spend().witness("PATH", &w).tx(tx).rejects();
    // full withdrawal must equal input amount
    let mut tx = cancel_full_tx();
    tx.inputs[0].amount = 4_000;
    spend().witness("PATH", &cancellation_w(false, N, 3_000)).tx(tx).rejects();
    // change layout used with change=false witness
    spend().witness("PATH", &cancellation_w(false, N, 3_000)).tx(cancel_change_tx()).rejects();
}

// --- exercise

fn exercise_change_tx() -> Tx {
    Tx {
        locktime: START,
        inputs: vec![inp(0x01, COLLATERAL, 5_000, &COV), fee_input()],
        outputs: vec![
            out(COLLATERAL, 2_000, &COV),
            out(OPTION, N, &BURN),
            out(SETTLEMENT, N * SPC, &COV),
            payout(COLLATERAL, 3_000),
            Output::fee(1_000),
        ],
        ..Default::default()
    }
}
fn exercise_full_tx() -> Tx {
    Tx {
        locktime: START,
        inputs: vec![inp(0x01, COLLATERAL, 3_000, &COV), fee_input()],
        outputs: vec![out(OPTION, N, &BURN), out(SETTLEMENT, N * SPC, &COV), payout(COLLATERAL, 3_000), Output::fee(1_000)],
        ..Default::default()
    }
}

#[test]
fn exercise_accepts() {
    spend().witness("PATH", &exercise_w(true, N, 3_000, 1_500)).tx(exercise_change_tx()).accepts();
    spend().witness("PATH", &exercise_w(false, N, 3_000, 1_500)).tx(exercise_full_tx()).accepts();
    // no upper expiry bound
    spend().witness("PATH", &exercise_w(false, N, 3_000, 1_500)).tx(Tx { locktime: EXPIRY + 1, ..exercise_full_tx() }).accepts();
}

#[test]
fn exercise_rejects() {
    let w = exercise_w(true, N, 3_000, 1_500);
    spend().witness("PATH", &w).tx(Tx { locktime: START - 1, ..exercise_change_tx() }).rejects();
    spend().witness("PATH", &w).tx(Tx { locktime: 100, ..exercise_change_tx() }).rejects();
    let mut tx = exercise_change_tx();
    for i in tx.inputs.iter_mut() {
        i.sequence = 0xffff_ffff;
    }
    spend().witness("PATH", &w).tx(tx).rejects();
    let mut tx = exercise_change_tx();
    tx.outputs[2].script = vec![0x55];
    spend().witness("PATH", &w).tx(tx).rejects();
    let mut tx = exercise_change_tx();
    tx.outputs[2].amount = 1_501;
    spend().witness("PATH", &w).tx(tx).rejects();
    let mut tx = exercise_change_tx();
    tx.outputs[2].asset = COLLATERAL;
    spend().witness("PATH", &w).tx(tx).rejects();
    let mut tx = exercise_change_tx();
    tx.outputs[1].script = vec![0x52];
    spend().witness("PATH", &w).tx(tx).rejects();
    let mut tx = exercise_change_tx();
    tx.outputs[2].amount = 1_000;
    spend().witness("PATH", &exercise_w(true, N, 3_000, 1_000)).tx(tx).rejects();
    let mut tx = exercise_change_tx();
    tx.outputs[0].amount = 1_000;
    spend().witness("PATH", &exercise_w(true, N, 4_000, 1_500)).tx(tx).rejects();
    spend().witness("PATH", &w).tx(Tx { index: 1, ..exercise_change_tx() }).rejects();
}

// --- settlement claim

fn settle_change_tx() -> Tx {
    Tx {
        locktime: START,
        inputs: vec![inp(0x01, SETTLEMENT, 2_000, &COV), fee_input()],
        outputs: vec![out(SETTLEMENT, 500, &COV), out(GRANTOR, N, &BURN), payout(SETTLEMENT, 1_500), Output::fee(1_000)],
        ..Default::default()
    }
}
fn settle_full_tx() -> Tx {
    Tx {
        locktime: START,
        inputs: vec![inp(0x01, SETTLEMENT, 1_500, &COV), fee_input()],
        outputs: vec![out(GRANTOR, N, &BURN), payout(SETTLEMENT, 1_500), Output::fee(1_000)],
        ..Default::default()
    }
}

#[test]
fn settlement_accepts() {
    spend().witness("PATH", &settlement_w(true, N, 1_500)).tx(settle_change_tx()).accepts();
    spend().witness("PATH", &settlement_w(false, N, 1_500)).tx(settle_full_tx()).accepts();
}

#[test]
fn settlement_rejects() {
    let w = settlement_w(true, N, 1_500);
    spend().witness("PATH", &w).tx(Tx { locktime: START - 1, ..settle_change_tx() }).rejects();
    let mut tx = settle_change_tx();
    tx.outputs[0].asset = COLLATERAL;
    spend().witness("PATH", &w).tx(tx).rejects();
    let mut tx = settle_change_tx();
    tx.outputs[1].asset = OPTION;
    spend().witness("PATH", &w).tx(tx).rejects();
    let mut tx = settle_change_tx();
    tx.outputs[1].script = vec![0x52];
    spend().witness("PATH", &w).tx(tx).rejects();
    let mut tx = settle_change_tx();
    tx.outputs[0].amount = 1_000;
    spend().witness("PATH", &settlement_w(true, N, 1_000)).tx(tx).rejects();
    let mut tx = settle_full_tx();
    tx.inputs[0].amount = 1_501;
    spend().witness("PATH", &settlement_w(false, N, 1_500)).tx(tx).rejects();
}

// --- expiry reclaim

fn expiry_change_tx() -> Tx {
    Tx {
        locktime: EXPIRY,
        inputs: vec![inp(0x01, COLLATERAL, 5_000, &COV), fee_input()],
        outputs: vec![out(COLLATERAL, 2_000, &COV), out(GRANTOR, N, &BURN), payout(COLLATERAL, 3_000), Output::fee(1_000)],
        ..Default::default()
    }
}
fn expiry_full_tx() -> Tx {
    Tx {
        locktime: EXPIRY,
        inputs: vec![inp(0x01, COLLATERAL, 3_000, &COV), fee_input()],
        outputs: vec![out(GRANTOR, N, &BURN), payout(COLLATERAL, 3_000), Output::fee(1_000)],
        ..Default::default()
    }
}

#[test]
fn expiry_accepts() {
    spend().witness("PATH", &expiry_w(true, N, 3_000)).tx(expiry_change_tx()).accepts();
    spend().witness("PATH", &expiry_w(false, N, 3_000)).tx(expiry_full_tx()).accepts();
}

#[test]
fn expiry_rejects() {
    let w = expiry_w(true, N, 3_000);
    spend().witness("PATH", &w).tx(Tx { locktime: EXPIRY - 1, ..expiry_change_tx() }).rejects();
    spend().witness("PATH", &w).tx(Tx { locktime: START, ..expiry_change_tx() }).rejects();
    let mut tx = expiry_change_tx();
    tx.outputs[1].amount = N + 1;
    spend().witness("PATH", &w).tx(tx).rejects();
    let mut tx = expiry_change_tx();
    tx.outputs[1].script = vec![0x52];
    spend().witness("PATH", &w).tx(tx).rejects();
    let mut tx = expiry_change_tx();
    tx.outputs[0].script = vec![0x55];
    spend().witness("PATH", &w).tx(tx).rejects();
    spend().witness("PATH", &expiry_w(true, N, 2_999)).tx({
        let mut tx = expiry_change_tx();
        tx.outputs[0].amount = 2_001;
        tx
    }).rejects();
}

#[test]
fn branch_selector_is_respected() {
    // Funding witness on a cancellation transaction, cancellation witness on a funding transaction.
    funding().tx(cancel_change_tx()).rejects();
    spend().witness("PATH", &cancellation_w(true, N, 3_000)).tx(funding_tx()).rejects();
    // Settlement witness on a collateral exercise transaction.
    spend().witness("PATH", &settlement_w(true, N, 3_000)).tx(exercise_change_tx()).rejects();
}
