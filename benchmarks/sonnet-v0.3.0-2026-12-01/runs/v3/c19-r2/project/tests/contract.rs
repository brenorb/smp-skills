mod common;
use common::{Input, Output, Spend, Tx};
use simplex::simplicityhl::elements::secp256k1_zkp::{Secp256k1, Generator};
use simplex::simplicityhl::elements::{
    AssetId, Transaction, confidential,
    confidential::{AssetBlindingFactor, ValueBlindingFactor},
};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");

// Asset bytes are symmetric, so byte order of the u256 view cannot matter.
const COLL: u8 = 0xc0;
const SETT: u8 = 0x5e;
const OPT: u8 = 0x11;
const GRA: u8 = 0x22;
const OPT_TOKEN: u8 = 0x33;
const GRA_TOKEN: u8 = 0x44;
const START: u32 = 600_000_000;
const EXPIRY: u32 = 700_000_000;
const COV: [u8; 1] = [0x51]; // shared covenant script
const BURN: [u8; 1] = [0x6a]; // bare OP_RETURN

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}
fn h(b: u8) -> &'static str {
    leak(format!("0x{}", hex::encode([b; 32])))
}
fn scalar(x: u8) -> String {
    let mut bytes = [0u8; 32];
    bytes[31] = x;
    format!("0x{}", hex::encode(bytes))
}

fn base(cpc: u64, spc: u64) -> Spend<'static> {
    Spend::new(SOURCE)
        .param("START_TIME", leak(START.to_string()))
        .param("EXPIRY_TIME", leak(EXPIRY.to_string()))
        .param("COLLATERAL_ASSET_ID", h(COLL))
        .param("SETTLEMENT_ASSET_ID", h(SETT))
        .param("OPTION_ASSET_ID", h(OPT))
        .param("GRANTOR_ASSET_ID", h(GRA))
        .param("OPTION_REISSUANCE_TOKEN_ID", h(OPT_TOKEN))
        .param("GRANTOR_REISSUANCE_TOKEN_ID", h(GRA_TOKEN))
        .param("COLLATERAL_PER_CONTRACT", leak(cpc.to_string()))
        .param("SETTLEMENT_PER_CONTRACT", leak(spc.to_string()))
}
fn spend() -> Spend<'static> {
    base(1000, 50)
}

fn out(asset: u8, amount: u64, script: &[u8]) -> Output {
    Output { asset: [asset; 32], amount, script: script.to_vec() }
}
fn inp(asset: u8, amount: u64, script: &[u8]) -> Input {
    Input { asset: [asset; 32], amount, script: script.to_vec(), ..Default::default() }
}

// ---------------------------------------------------------------- Funding

fn funding_w(settle: u64, blinds: [u8; 8]) -> &'static str {
    let b: Vec<String> = blinds.iter().map(|x| scalar(*x)).collect();
    leak(format!("Left(Left(({}, {})))", settle, b.join(", ")))
}
fn fw(settle: u64) -> &'static str {
    funding_w(settle, [0; 8])
}

fn funding_tx() -> Tx {
    Tx {
        inputs: vec![
            Input { issuance: Some(5), ..inp(OPT_TOKEN, 1, &COV) },
            Input { issuance: Some(5), txid: [0x0b; 32], ..inp(GRA_TOKEN, 1, &COV) },
            Input { txid: [0x0c; 32], ..inp(COLL, 20_000, &[0x53]) },
        ],
        outputs: vec![
            out(OPT_TOKEN, 1, &COV),
            out(GRA_TOKEN, 1, &COV),
            out(COLL, 5000, &COV),
            out(OPT, 5, &[0x60]),
            out(GRA, 5, &[0x61]),
            Output::fee(1000),
        ],
        ..Default::default()
    }
}

#[test]
fn funding_accepts_at_index_0_and_1() {
    spend().witness("PATH", fw(250)).tx(funding_tx()).accepts();
    spend().witness("PATH", fw(250)).tx(Tx { index: 1, ..funding_tx() }).accepts();
}

#[test]
fn funding_rejects_other_index() {
    spend().witness("PATH", fw(250)).tx(Tx { index: 2, ..funding_tx() }).rejects();
}

#[test]
fn funding_unconstrained_fields_accept() {
    // option/grantor output scripts arbitrary, extra outputs, no settlement in/out.
    let mut tx = funding_tx();
    tx.outputs[3].script = vec![0x6a];
    tx.outputs[4].script = COV.to_vec();
    tx.outputs.insert(5, out(SETT, 1, &[0x77]));
    spend().witness("PATH", fw(250)).tx(tx).accepts();
    // Blinding-factor witnesses are irrelevant for explicit tokens.
    spend().witness("PATH", funding_w(250, [1, 2, 3, 4, 5, 6, 7, 8])).tx(funding_tx()).accepts();
}

#[test]
fn funding_token_positions() {
    let mut t = funding_tx();
    t.inputs[0].amount = 2;
    spend().witness("PATH", fw(250)).tx(t).rejects();
    let mut t = funding_tx();
    t.outputs[1].amount = 2;
    spend().witness("PATH", fw(250)).tx(t).rejects();
    let mut t = funding_tx();
    t.inputs[1].asset = [OPT_TOKEN; 32];
    spend().witness("PATH", fw(250)).tx(t).rejects();
    let mut t = funding_tx();
    t.outputs[0].asset = [GRA_TOKEN; 32];
    spend().witness("PATH", fw(250)).tx(t).rejects();
}

#[test]
fn funding_scripts() {
    let mut t = funding_tx();
    t.inputs[0].script = vec![0x55];
    spend().witness("PATH", fw(250)).tx(t).rejects();
    let mut t = funding_tx();
    t.inputs[1].script = vec![0x55];
    spend().witness("PATH", fw(250)).tx(t).rejects();
    // input0=output0 and input1=output1 but output0 != output1
    let mut t = funding_tx();
    t.inputs[1].script = vec![0x55];
    t.outputs[1].script = vec![0x55];
    spend().witness("PATH", fw(250)).tx(t).rejects();
    let mut t = funding_tx();
    t.outputs[2].script = vec![0x55];
    spend().witness("PATH", fw(250)).tx(t).rejects();
}

#[test]
fn funding_issuance_amounts() {
    let mut t = funding_tx();
    t.inputs[1].issuance = Some(6);
    spend().witness("PATH", fw(250)).tx(t).rejects();
    let mut t = funding_tx();
    t.inputs[1].issuance = None;
    spend().witness("PATH", fw(250)).tx(t).rejects();
    let mut t = funding_tx();
    t.inputs[0].issuance = None;
    spend().witness("PATH", fw(250)).tx(t).rejects();
}

#[test]
fn funding_collateral_and_settlement_ratios() {
    let mut t = funding_tx();
    t.outputs[2].amount = 5001;
    spend().witness("PATH", fw(250)).tx(t).rejects();
    let mut t = funding_tx();
    t.outputs[2].amount = 6000;
    spend().witness("PATH", fw(250)).tx(t).rejects();
    let mut t = funding_tx();
    t.outputs[2].asset = [SETT; 32];
    spend().witness("PATH", fw(250)).tx(t).rejects();
    spend().witness("PATH", fw(251)).tx(funding_tx()).rejects();
    spend().witness("PATH", fw(300)).tx(funding_tx()).rejects();
}

#[test]
fn funding_option_and_grantor_outputs() {
    let mut t = funding_tx();
    t.outputs[3].amount = 4;
    spend().witness("PATH", fw(250)).tx(t).rejects();
    let mut t = funding_tx();
    t.outputs[4].asset = [OPT; 32];
    spend().witness("PATH", fw(250)).tx(t).rejects();
    let mut t = funding_tx();
    t.outputs.truncate(4);
    spend().witness("PATH", fw(250)).tx(t).rejects();
}

// Confidential option-token commitments at input 0 (abf 7, vbf 9) and output 0 (abf 11, vbf 13).
fn b32(x: u8) -> [u8; 32] {
    let mut b = [0u8; 32];
    b[31] = x;
    b
}
fn commit(abf: u8, vbf: u8) -> (confidential::Asset, confidential::Value) {
    let secp = Secp256k1::new();
    let id = AssetId::from_byte_array([OPT_TOKEN; 32]);
    let a = confidential::Asset::new_confidential(&secp, id, AssetBlindingFactor::from_slice(&b32(abf)).unwrap());
    let generator: Generator = a.commitment().unwrap();
    let v = confidential::Value::new_confidential(&secp, 1, generator, ValueBlindingFactor::from_slice(&b32(vbf)).unwrap());
    (a, v)
}
fn flip_asset(a: confidential::Asset) -> confidential::Asset {
    let mut bytes = a.commitment().unwrap().serialize().to_vec();
    bytes[0] ^= 1;
    confidential::Asset::from_commitment(&bytes).unwrap()
}
fn flip_value(v: confidential::Value) -> confidential::Value {
    let mut bytes = v.commitment().unwrap().serialize().to_vec();
    bytes[0] ^= 1;
    confidential::Value::from_commitment(&bytes).unwrap()
}
fn conf_option(tx: &mut Transaction, utxos: &mut Vec<ElementsUtxo>) {
    let (a, v) = commit(7, 9);
    utxos[0].asset = a;
    utxos[0].value = v;
    let (a, v) = commit(11, 13);
    tx.output[0].asset = a;
    tx.output[0].value = v;
}
fn conf_option_negated(tx: &mut Transaction, utxos: &mut Vec<ElementsUtxo>) {
    conf_option(tx, utxos);
    utxos[0].asset = flip_asset(utxos[0].asset);
    tx.output[0].value = flip_value(tx.output[0].value);
}
fn conf_asset_explicit_value(tx: &mut Transaction, utxos: &mut Vec<ElementsUtxo>) {
    conf_option(tx, utxos);
    utxos[0].value = confidential::Value::Explicit(1);
}

#[test]
fn funding_confidential_tokens() {
    let tx = Tx { edit: Some(conf_option), ..funding_tx() };
    let good = funding_w(250, [7, 9, 0, 0, 11, 13, 0, 0]);
    spend().witness("PATH", good).tx(tx.clone()).accepts();
    // Sign-insensitive y comparison.
    let neg = Tx { edit: Some(conf_option_negated), ..funding_tx() };
    spend().witness("PATH", good).tx(neg).accepts();
    // Wrong blinding factors.
    spend().witness("PATH", funding_w(250, [8, 9, 0, 0, 11, 13, 0, 0])).tx(tx.clone()).rejects();
    spend().witness("PATH", funding_w(250, [7, 10, 0, 0, 11, 13, 0, 0])).tx(tx.clone()).rejects();
    spend().witness("PATH", funding_w(250, [7, 9, 0, 0, 7, 9, 0, 0])).tx(tx.clone()).rejects();
    // Confidential asset with explicit value is neither accepted form.
    let mixed = Tx { edit: Some(conf_asset_explicit_value), ..funding_tx() };
    spend().witness("PATH", good).tx(mixed).rejects();
    // Commitment to the grantor token under the option slot.
    let mut swapped = funding_tx();
    swapped.edit = Some(conf_option);
    spend().witness("PATH", good).param("OPTION_REISSUANCE_TOKEN_ID", h(GRA_TOKEN))
        .param("GRANTOR_REISSUANCE_TOKEN_ID", h(GRA_TOKEN)).tx(swapped).rejects();
}

// ---------------------------------------------------------------- Withdrawal branches

fn exercise_w(change: bool, n: u64, c: u64, s: u64) -> &'static str {
    leak(format!("Left(Right(Left(({change}, {n}, {c}, {s}))))"))
}
fn settlement_w(change: bool, n: u64, s: u64) -> &'static str {
    leak(format!("Left(Right(Right(({change}, {n}, {s}))))"))
}
fn expiry_w(change: bool, n: u64, c: u64) -> &'static str {
    leak(format!("Right(Left(({change}, {n}, {c})))"))
}
fn cancel_w(change: bool, n: u64, c: u64) -> &'static str {
    leak(format!("Right(Right(({change}, {n}, {c})))"))
}

fn wtx(locktime: u32, input_asset: u8, input_amount: u64, outputs: Vec<Output>) -> Tx {
    let mut outputs = outputs;
    outputs.push(Output::fee(1000));
    Tx { locktime, inputs: vec![inp(input_asset, input_amount, &COV)], outputs, ..Default::default() }
}

fn exercise_change() -> Tx {
    wtx(START, COLL, 10_000, vec![out(COLL, 5000, &COV), out(OPT, 5, &BURN), out(SETT, 250, &COV)])
}
fn exercise_nochange() -> Tx {
    wtx(START, COLL, 10_000, vec![out(OPT, 10, &BURN), out(SETT, 500, &COV)])
}

#[test]
fn exercise_accepts() {
    spend().witness("PATH", exercise_w(true, 5, 5000, 250)).tx(exercise_change()).accepts();
    spend().witness("PATH", exercise_w(false, 10, 10_000, 500)).tx(exercise_nochange()).accepts();
    // Later lock time, burn with payload, extra inputs/outputs.
    let mut t = exercise_change();
    t.locktime = START + 1;
    t.outputs[1].script = vec![0x6a, 0x01, 0xff];
    t.inputs.push(Input { txid: [0x0d; 32], ..inp(SETT, 250, &[0x53]) });
    t.outputs.push(out(COLL, 5000, &[0x70]));
    spend().witness("PATH", exercise_w(true, 5, 5000, 250)).tx(t).accepts();
    // No expiry upper bound.
    let mut t = exercise_change();
    t.locktime = EXPIRY + 5;
    spend().witness("PATH", exercise_w(true, 5, 5000, 250)).tx(t).accepts();
}

#[test]
fn exercise_time_lock() {
    let w = exercise_w(true, 5, 5000, 250);
    spend().witness("PATH", w).tx(Tx { locktime: START - 1, ..exercise_change() }).rejects();
    let mut t = exercise_change();
    t.inputs[0].sequence = 0xffff_ffff; // final: effective lock time zero
    spend().witness("PATH", w).tx(t).rejects();
    spend().witness("PATH", w).tx(Tx { locktime: 1000, ..exercise_change() }).rejects();
}

#[test]
fn exercise_rejections() {
    let w = exercise_w(true, 5, 5000, 250);
    let mut t = exercise_change();
    t.outputs[1].script = vec![0x52];
    spend().witness("PATH", w).tx(t).rejects(); // not a burn
    let mut t = exercise_change();
    t.outputs[1].amount = 4;
    spend().witness("PATH", w).tx(t).rejects();
    let mut t = exercise_change();
    t.outputs[1].asset = [GRA; 32];
    spend().witness("PATH", w).tx(t).rejects();
    let mut t = exercise_change();
    t.outputs[2].script = vec![0x52];
    spend().witness("PATH", w).tx(t).rejects(); // settlement not at covenant script
    let mut t = exercise_change();
    t.outputs[2].amount = 249;
    spend().witness("PATH", w).tx(t).rejects();
    let mut t = exercise_change();
    t.outputs[2].asset = [COLL; 32];
    spend().witness("PATH", w).tx(t).rejects();
    // Ratio mismatches (outputs adjusted to match witness).
    spend().witness("PATH", exercise_w(true, 5, 5000, 251)).tx({
        let mut t = exercise_change(); t.outputs[2].amount = 251; t }).rejects();
    spend().witness("PATH", exercise_w(true, 4, 5000, 250)).tx({
        let mut t = exercise_change(); t.outputs[1].amount = 4; t }).rejects();
    // No-change requires full withdrawal.
    spend().witness("PATH", exercise_w(false, 9, 9000, 450)).tx(
        wtx(START, COLL, 10_000, vec![out(OPT, 9, &BURN), out(SETT, 450, &COV)])).rejects();
}

#[test]
fn withdrawal_helper() {
    let w = exercise_w(true, 5, 5000, 250);
    // Must execute at input 0.
    let mut t = exercise_change();
    t.inputs.push(inp(COLL, 10_000, &COV));
    spend().witness("PATH", w).tx(Tx { index: 1, ..t.clone() }).rejects();
    spend().witness("PATH", w).tx(t).accepts();
    // Change output: script, asset, amount.
    let mut t = exercise_change();
    t.outputs[0].script = vec![0x52];
    spend().witness("PATH", w).tx(t).rejects();
    let mut t = exercise_change();
    t.outputs[0].asset = [SETT; 32];
    spend().witness("PATH", w).tx(t).rejects();
    let mut t = exercise_change();
    t.outputs[0].amount = 5001;
    spend().witness("PATH", w).tx(t).rejects();
    // Borrow rejects: withdraw 20000 from 10000.
    spend().witness("PATH", exercise_w(true, 20, 20_000, 1000)).tx(
        wtx(START, COLL, 10_000, vec![out(COLL, 0, &COV), out(OPT, 20, &BURN), out(SETT, 1000, &COV)])).rejects();
    // Zero change allowed.
    spend().witness("PATH", exercise_w(true, 10, 10_000, 500)).tx(
        wtx(START, COLL, 10_000, vec![out(COLL, 0, &COV), out(OPT, 10, &BURN), out(SETT, 500, &COV)])).accepts();
    // Input asset ID is not compared with the nominal asset.
    let mut t = exercise_change();
    t.inputs[0].asset = [0x99; 32];
    spend().witness("PATH", w).tx(t).accepts();
}

fn confidential_input(_tx: &mut Transaction, utxos: &mut Vec<ElementsUtxo>) {
    let (_, v) = commit(1, 2);
    utxos[0].value = v;
}

#[test]
fn withdrawal_requires_explicit_input() {
    let t = Tx { edit: Some(confidential_input), ..exercise_nochange() };
    spend().witness("PATH", exercise_w(false, 10, 10_000, 500)).tx(t).rejects();
}

fn settlement_change() -> Tx {
    wtx(START, SETT, 1000, vec![out(SETT, 750, &COV), out(GRA, 5, &BURN)])
}

#[test]
fn settlement_branch() {
    spend().witness("PATH", settlement_w(true, 5, 250)).tx(settlement_change()).accepts();
    spend().witness("PATH", settlement_w(false, 20, 1000)).tx(
        wtx(START, SETT, 1000, vec![out(GRA, 20, &BURN), out(COLL, 9, &[0x70])])).accepts();
    spend().witness("PATH", settlement_w(true, 5, 250)).tx(Tx { locktime: START - 1, ..settlement_change() }).rejects();
    let mut t = settlement_change();
    t.outputs[0].asset = [COLL; 32];
    spend().witness("PATH", settlement_w(true, 5, 250)).tx(t).rejects();
    let mut t = settlement_change();
    t.outputs[1].asset = [OPT; 32];
    spend().witness("PATH", settlement_w(true, 5, 250)).tx(t).rejects();
    let mut t = settlement_change();
    t.outputs[1].script = vec![0x52];
    spend().witness("PATH", settlement_w(true, 5, 250)).tx(t).rejects();
    spend().witness("PATH", settlement_w(true, 5, 260)).tx({
        let mut t = settlement_change(); t.outputs[0].amount = 740; t }).rejects();
}

fn expiry_change() -> Tx {
    wtx(EXPIRY, COLL, 10_000, vec![out(COLL, 7000, &COV), out(GRA, 3, &BURN)])
}

#[test]
fn expiry_branch() {
    spend().witness("PATH", expiry_w(true, 3, 3000)).tx(expiry_change()).accepts();
    spend().witness("PATH", expiry_w(false, 10, 10_000)).tx(
        wtx(EXPIRY, COLL, 10_000, vec![out(GRA, 10, &BURN)])).accepts();
    spend().witness("PATH", expiry_w(true, 3, 3000)).tx(Tx { locktime: EXPIRY - 1, ..expiry_change() }).rejects();
    spend().witness("PATH", expiry_w(true, 3, 3000)).tx(Tx { locktime: START, ..expiry_change() }).rejects();
    let mut t = expiry_change();
    t.outputs[1].amount = 2;
    spend().witness("PATH", expiry_w(true, 3, 3000)).tx(t).rejects();
    spend().witness("PATH", expiry_w(true, 3, 3500)).tx({
        let mut t = expiry_change(); t.outputs[0].amount = 6500; t }).rejects();
}

fn cancel_change() -> Tx {
    wtx(0, COLL, 10_000, vec![out(COLL, 6000, &COV), out(OPT, 4, &BURN), out(GRA, 4, &BURN)])
}

#[test]
fn cancellation_branch() {
    // No time condition: lock time 0, final sequence.
    spend().witness("PATH", cancel_w(true, 4, 4000)).tx(cancel_change()).accepts();
    let mut t = cancel_change();
    t.inputs[0].sequence = 0xffff_ffff;
    spend().witness("PATH", cancel_w(true, 4, 4000)).tx(t).accepts();
    spend().witness("PATH", cancel_w(false, 10, 10_000)).tx(
        wtx(0, COLL, 10_000, vec![out(OPT, 10, &BURN), out(GRA, 10, &BURN)])).accepts();
    // Burns swapped / missing / wrong amount.
    let mut t = cancel_change();
    t.outputs.swap(1, 2);
    spend().witness("PATH", cancel_w(true, 4, 4000)).tx(t).rejects();
    let mut t = cancel_change();
    t.outputs[2].script = vec![0x52];
    spend().witness("PATH", cancel_w(true, 4, 4000)).tx(t).rejects();
    let mut t = cancel_change();
    t.outputs[1].amount = 5;
    spend().witness("PATH", cancel_w(true, 4, 4000)).tx(t).rejects();
    spend().witness("PATH", cancel_w(true, 4, 4001)).tx({
        let mut t = cancel_change(); t.outputs[0].amount = 5999; t }).rejects();
}

#[test]
fn exact_ratio_zero_denominator() {
    // COLLATERAL_PER_CONTRACT = 0: passes only for c = 0 and n = 0.
    let t = wtx(0, COLL, 10_000, vec![out(COLL, 10_000, &COV), out(OPT, 0, &BURN), out(GRA, 0, &BURN)]);
    base(0, 50).witness("PATH", cancel_w(true, 0, 0)).tx(t).accepts();
    let t = wtx(0, COLL, 10_000, vec![out(COLL, 10_000, &COV), out(OPT, 1, &BURN), out(GRA, 1, &BURN)]);
    base(0, 50).witness("PATH", cancel_w(true, 1, 0)).tx(t).rejects();
    let t = wtx(0, COLL, 10_000, vec![out(COLL, 9_000, &COV), out(OPT, 0, &BURN), out(GRA, 0, &BURN)]);
    base(0, 50).witness("PATH", cancel_w(true, 0, 1000)).tx(t).rejects();
}
