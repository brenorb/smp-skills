mod common;
use common::{Input, Output, Spend, Tx};
use simplex::simplicityhl::elements::{
    self, confidential, secp256k1_zkp,
    secp256k1_zkp::{Generator, PedersenCommitment},
};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");

const COLLATERAL: [u8; 32] = [0x11; 32];
const SETTLEMENT: [u8; 32] = [0x22; 32];
const OPTION: [u8; 32] = [0x33; 32];
const GRANTOR: [u8; 32] = [0x44; 32];
const OPTION_TOKEN: [u8; 32] = [0x55; 32];
const GRANTOR_TOKEN: [u8; 32] = [0x66; 32];
const START: u32 = 1_700_000_000;
const EXPIRY: u32 = 1_800_000_000;
// COLLATERAL_PER_CONTRACT = 1000, SETTLEMENT_PER_CONTRACT = 500

fn cov() -> Vec<u8> { vec![0x51, 0x20, 0xc0] }
fn burn_script() -> Vec<u8> { vec![0x6a, 0x01, 0xab] }
fn hex32(b: [u8; 32]) -> String { format!("0x{}", hex::encode(b)) }

fn spend_with<'a>(cpc: u64, spc: u64) -> Spend<'a> {
    Spend::new(SOURCE)
        .param("START_TIME", &START.to_string())
        .param("EXPIRY_TIME", &EXPIRY.to_string())
        .param("COLLATERAL_ASSET_ID", &hex32(COLLATERAL))
        .param("SETTLEMENT_ASSET_ID", &hex32(SETTLEMENT))
        .param("OPTION_ASSET_ID", &hex32(OPTION))
        .param("GRANTOR_ASSET_ID", &hex32(GRANTOR))
        .param("OPTION_REISSUANCE_TOKEN_ID", &hex32(OPTION_TOKEN))
        .param("GRANTOR_REISSUANCE_TOKEN_ID", &hex32(GRANTOR_TOKEN))
        .param("COLLATERAL_PER_CONTRACT", &cpc.to_string())
        .param("SETTLEMENT_PER_CONTRACT", &spc.to_string())
}
fn spend<'a>() -> Spend<'a> { spend_with(1000, 500) }

fn out(asset: [u8; 32], amount: u64, script: Vec<u8>) -> Output { Output { asset, amount, script } }
fn inp(asset: [u8; 32], amount: u64, script: Vec<u8>) -> Input {
    Input { asset, amount, script, ..Default::default() }
}

// ---------------------------------------------------------------- Funding

fn funding_tx(n: u64, collateral: u64) -> Tx {
    Tx {
        inputs: vec![
            Input { issuance: Some(n), ..inp(OPTION_TOKEN, 1, cov()) },
            Input { txid: [0x0b; 32], issuance: Some(n), ..inp(GRANTOR_TOKEN, 1, cov()) },
            Input { txid: [0x0c; 32], ..inp(COLLATERAL, 1_000_000, vec![0x53]) },
        ],
        outputs: vec![
            out(OPTION_TOKEN, 1, cov()),
            out(GRANTOR_TOKEN, 1, cov()),
            out(COLLATERAL, collateral, cov()),
            out(OPTION, n, vec![0x54]),
            out(GRANTOR, n, vec![0x55]),
            Output::fee(1_000),
        ],
        ..Default::default()
    }
}

fn funding_w(s: u64, bfs: [u64; 8]) -> String {
    let b: Vec<String> = bfs.iter().map(|x| x.to_string()).collect();
    format!("Left(Left(({s}, {})))", b.join(", "))
}
fn funding<'a>(s: u64) -> Spend<'a> { spend().witness("PATH", &funding_w(s, [0; 8])) }

#[test]
fn funding_accepts_explicit_tokens() {
    // n = 10, c = 10 * 1000, s = 10 * 500
    funding(5000).tx(funding_tx(10, 10_000)).accepts();
    // executed from input 1 as well
    funding(5000).tx(Tx { index: 1, ..funding_tx(10, 10_000) }).accepts();
}

#[test]
fn funding_rejects_wrong_index() {
    funding(5000).tx(Tx { index: 2, ..funding_tx(10, 10_000) }).rejects();
}

#[test]
fn funding_rejects_bad_ratios() {
    funding(5000).tx(funding_tx(10, 10_001)).rejects(); // remainder
    funding(5000).tx(funding_tx(10, 9_000)).rejects(); // quotient
    funding(5001).tx(funding_tx(10, 10_000)).rejects(); // settlement remainder
    funding(4500).tx(funding_tx(10, 10_000)).rejects(); // settlement quotient
}

#[test]
fn funding_zero_denominator_semantics() {
    // b = 0: div_mod_64 returns (0, a); passes only when a = 0 and n = 0
    spend_with(0, 0).witness("PATH", &funding_w(0, [0; 8])).tx(funding_tx(0, 0)).accepts();
    spend_with(0, 0).witness("PATH", &funding_w(0, [0; 8])).tx(funding_tx(0, 1)).rejects();
    spend_with(0, 0).witness("PATH", &funding_w(1, [0; 8])).tx(funding_tx(0, 0)).rejects();
    spend_with(0, 500).witness("PATH", &funding_w(5000, [0; 8])).tx(funding_tx(10, 0)).rejects();
}

#[test]
fn funding_rejects_issuance_mismatch() {
    let mut tx = funding_tx(10, 10_000);
    tx.inputs[1].issuance = Some(9);
    funding(5000).tx(tx).rejects();
    let mut tx = funding_tx(10, 10_000);
    tx.inputs[1].issuance = None;
    funding(5000).tx(tx).rejects();
}

#[test]
fn funding_rejects_token_errors() {
    let mut tx = funding_tx(10, 10_000);
    tx.inputs[0].asset = GRANTOR_TOKEN; // tokens swapped at input 0
    funding(5000).tx(tx).rejects();
    let mut tx = funding_tx(10, 10_000);
    tx.outputs[1].amount = 2; // token amount must be one
    funding(5000).tx(tx).rejects();
    let mut tx = funding_tx(10, 10_000);
    tx.inputs[0].amount = 2;
    funding(5000).tx(tx).rejects();
    let mut tx = funding_tx(10, 10_000);
    tx.outputs[0].asset = OPTION;
    funding(5000).tx(tx).rejects();
}

#[test]
fn funding_rejects_script_errors() {
    for i in 0..3 {
        let mut tx = funding_tx(10, 10_000);
        tx.outputs[i].script = vec![0x5a];
        funding(5000).tx(tx).rejects();
    }
    let mut tx = funding_tx(10, 10_000);
    tx.inputs[1].script = vec![0x5a];
    funding(5000).tx(tx).rejects();
    // all covenant positions moved together to another (shared) script still accept
    let mut tx = funding_tx(10, 10_000);
    for i in 0..2 { tx.inputs[i].script = vec![0x5b]; }
    for i in 0..3 { tx.outputs[i].script = vec![0x5b]; }
    funding(5000).tx(tx).accepts();
}

#[test]
fn funding_rejects_wrong_assets_and_amounts() {
    let mut tx = funding_tx(10, 10_000);
    tx.outputs[2].asset = SETTLEMENT;
    funding(5000).tx(tx).rejects();
    let mut tx = funding_tx(10, 10_000);
    tx.outputs[3].amount = 11;
    funding(5000).tx(tx).rejects();
    let mut tx = funding_tx(10, 10_000);
    tx.outputs[4].asset = OPTION;
    funding(5000).tx(tx).rejects();
    let mut tx = funding_tx(10, 10_000);
    tx.outputs.truncate(4);
    funding(5000).tx(tx).rejects();
}

// Confidential reissuance tokens ------------------------------------------

fn be32(x: u8) -> [u8; 32] { let mut b = [0u8; 32]; b[31] = x; b }

fn conf(token: [u8; 32], abf: u8, vbf: u8) -> (confidential::Asset, confidential::Value) {
    let secp = secp256k1_zkp::Secp256k1::new();
    let id = elements::AssetId::from_byte_array(token);
    let abf = confidential::AssetBlindingFactor::from_slice(&be32(abf)).unwrap();
    let vbf = confidential::ValueBlindingFactor::from_slice(&be32(vbf)).unwrap();
    let asset = confidential::Asset::new_confidential(&secp, id, abf);
    let generator = asset.into_asset_gen(&secp).unwrap();
    let value = confidential::Value::new_confidential(&secp, 1, generator, vbf);
    (asset, value)
}

fn negate(asset: confidential::Asset, value: confidential::Value) -> (confidential::Asset, confidential::Value) {
    let confidential::Asset::Confidential(g) = asset else { panic!() };
    let confidential::Value::Confidential(v) = value else { panic!() };
    let mut gb = g.serialize();
    gb[0] ^= 1;
    let mut vb = v.serialize();
    vb[0] ^= 1;
    (
        confidential::Asset::Confidential(Generator::from_slice(&gb).unwrap()),
        confidential::Value::Confidential(PedersenCommitment::from_slice(&vb).unwrap()),
    )
}

// Blinding factors: inputs option (5,7), grantor (13,17); outputs option (9,11), grantor (19,23)
fn edit_all_conf(tx: &mut elements::Transaction, utxos: &mut Vec<ElementsUtxo>) {
    (utxos[0].asset, utxos[0].value) = conf(OPTION_TOKEN, 5, 7);
    (utxos[1].asset, utxos[1].value) = conf(GRANTOR_TOKEN, 13, 17);
    (tx.output[0].asset, tx.output[0].value) = conf(OPTION_TOKEN, 9, 11);
    (tx.output[1].asset, tx.output[1].value) = conf(GRANTOR_TOKEN, 19, 23);
}
fn edit_negated(tx: &mut elements::Transaction, utxos: &mut Vec<ElementsUtxo>) {
    edit_all_conf(tx, utxos);
    let (a, v) = conf(OPTION_TOKEN, 9, 11);
    (tx.output[0].asset, tx.output[0].value) = negate(a, v);
    let (a, v) = conf(GRANTOR_TOKEN, 13, 17);
    (utxos[1].asset, utxos[1].value) = negate(a, v);
}
fn edit_mixed(tx: &mut elements::Transaction, utxos: &mut Vec<ElementsUtxo>) {
    edit_all_conf(tx, utxos);
    utxos[0].value = confidential::Value::Explicit(1); // confidential asset, explicit value
}
fn edit_wrong_token(tx: &mut elements::Transaction, utxos: &mut Vec<ElementsUtxo>) {
    edit_all_conf(tx, utxos);
    (utxos[0].asset, utxos[0].value) = conf(GRANTOR_TOKEN, 5, 7);
}
fn edit_only_output_conf(tx: &mut elements::Transaction, _: &mut Vec<ElementsUtxo>) {
    (tx.output[0].asset, tx.output[0].value) = conf(OPTION_TOKEN, 9, 11);
}

const CONF_BFS: [u64; 8] = [5, 7, 13, 17, 9, 11, 19, 23];

fn conf_tx(edit: fn(&mut elements::Transaction, &mut Vec<ElementsUtxo>)) -> Tx {
    Tx { edit: Some(edit), ..funding_tx(10, 10_000) }
}

#[test]
fn funding_accepts_confidential_tokens() {
    spend().witness("PATH", &funding_w(5000, CONF_BFS)).tx(conf_tx(edit_all_conf)).accepts();
    // sign-insensitive comparison: negated actual commitments still accepted
    spend().witness("PATH", &funding_w(5000, CONF_BFS)).tx(conf_tx(edit_negated)).accepts();
    // explicit and confidential positions can be mixed across positions
    let bfs = [0, 0, 0, 0, 9, 11, 0, 0];
    spend().witness("PATH", &funding_w(5000, bfs)).tx(conf_tx(edit_only_output_conf)).accepts();
}

#[test]
fn funding_rejects_bad_confidential_tokens() {
    for k in 0..8 {
        let mut bfs = CONF_BFS;
        bfs[k] += 1;
        spend().witness("PATH", &funding_w(5000, bfs)).tx(conf_tx(edit_all_conf)).rejects();
    }
    spend().witness("PATH", &funding_w(5000, CONF_BFS)).tx(conf_tx(edit_mixed)).rejects();
    spend().witness("PATH", &funding_w(5000, CONF_BFS)).tx(conf_tx(edit_wrong_token)).rejects();
}

const ASYM: [u8; 32] = [
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26,
    27, 28, 29, 30, 31, 32,
];
fn edit_asym_conf(tx: &mut elements::Transaction, utxos: &mut Vec<ElementsUtxo>) {
    (utxos[0].asset, utxos[0].value) = conf(ASYM, 5, 7);
    (tx.output[0].asset, tx.output[0].value) = conf(ASYM, 9, 11);
}

#[test]
fn funding_byte_order_with_asymmetric_token_id() {
    let mut tx = funding_tx(10, 10_000);
    tx.inputs[0].asset = ASYM;
    tx.outputs[0].asset = ASYM;
    let s = || spend().param("OPTION_REISSUANCE_TOKEN_ID", &hex32(ASYM));
    s().witness("PATH", &funding_w(5000, [0; 8])).tx(tx.clone()).accepts();
    let bfs = [5, 7, 0, 0, 9, 11, 0, 0];
    s().witness("PATH", &funding_w(5000, bfs)).tx(Tx { edit: Some(edit_asym_conf), ..tx.clone() }).accepts();
    let mut rev = ASYM;
    rev.reverse();
    spend().param("OPTION_REISSUANCE_TOKEN_ID", &hex32(rev))
        .witness("PATH", &funding_w(5000, bfs)).tx(Tx { edit: Some(edit_asym_conf), ..tx }).rejects();
}

// ---------------------------------------------------------------- Withdrawal branches

fn change_out(asset: [u8; 32], amount: u64) -> Output { out(asset, amount, cov()) }
fn burn(asset: [u8; 32], amount: u64) -> Output { out(asset, amount, burn_script()) }

fn tx_with(locktime: u32, input: Input, outputs: Vec<Output>) -> Tx {
    let mut outputs = outputs;
    outputs.push(Output::fee(1_000));
    Tx { locktime, inputs: vec![input, inp([0x77; 32], 5_000, vec![0x53])], outputs, ..Default::default() }
}

// Exercise: Left(Right(Left((change, n, c, s))))
fn exercise<'a>(change: bool, n: u64, c: u64, s: u64) -> Spend<'a> {
    spend().witness("PATH", &format!("Left(Right(Left(({change}, {n}, {c}, {s}))))"))
}
fn exercise_tx(change: bool, lt: u32, n: u64, c: u64, s: u64, input_amount: u64) -> Tx {
    let mut outs = vec![];
    if change { outs.push(change_out(COLLATERAL, input_amount - c)); }
    outs.push(burn(OPTION, n));
    outs.push(out(SETTLEMENT, s, cov()));
    outs.push(out(COLLATERAL, c, vec![0x59])); // released collateral, unconstrained
    tx_with(lt, inp(COLLATERAL, input_amount, cov()), outs)
}

#[test]
fn exercise_accepts() {
    exercise(true, 4, 4000, 2000).tx(exercise_tx(true, START, 4, 4000, 2000, 10_000)).accepts();
    exercise(false, 10, 10_000, 5000).tx(exercise_tx(false, START, 10, 10_000, 5000, 10_000)).accepts();
    // zero change allowed
    exercise(true, 10, 10_000, 5000).tx(exercise_tx(true, START, 10, 10_000, 5000, 10_000)).accepts();
    // no upper expiry bound
    exercise(true, 4, 4000, 2000).tx(exercise_tx(true, EXPIRY + 1, 4, 4000, 2000, 10_000)).accepts();
}

#[test]
fn exercise_rejects() {
    // before START
    exercise(true, 4, 4000, 2000).tx(exercise_tx(true, START - 1, 4, 4000, 2000, 10_000)).rejects();
    // final sequence: effective lock time zero
    let mut tx = exercise_tx(true, START, 4, 4000, 2000, 10_000);
    for i in &mut tx.inputs { i.sequence = 0xffff_ffff; }
    exercise(true, 4, 4000, 2000).tx(tx).rejects();
    // ratios
    exercise(true, 4, 4001, 2000).tx(exercise_tx(true, START, 4, 4001, 2000, 10_000)).rejects();
    exercise(true, 4, 4000, 2001).tx(exercise_tx(true, START, 4, 4000, 2001, 10_000)).rejects();
    exercise(true, 5, 4000, 2000).tx(exercise_tx(true, START, 5, 4000, 2000, 10_000)).rejects();
    // no-change requires full withdrawal
    exercise(false, 4, 4000, 2000).tx(exercise_tx(false, START, 4, 4000, 2000, 10_000)).rejects();
    // change borrow
    let tx = exercise_tx(false, START, 12, 12_000, 6000, 10_000);
    let mut tx2 = tx.clone();
    tx2.outputs.insert(0, change_out(COLLATERAL, 0));
    exercise(true, 12, 12_000, 6000).tx(tx2).rejects();
    // wrong change amount / asset / script
    let mut tx = exercise_tx(true, START, 4, 4000, 2000, 10_000);
    tx.outputs[0].amount = 5999;
    exercise(true, 4, 4000, 2000).tx(tx).rejects();
    let mut tx = exercise_tx(true, START, 4, 4000, 2000, 10_000);
    tx.outputs[0].asset = SETTLEMENT;
    exercise(true, 4, 4000, 2000).tx(tx).rejects();
    let mut tx = exercise_tx(true, START, 4, 4000, 2000, 10_000);
    tx.outputs[0].script = vec![0x5a];
    exercise(true, 4, 4000, 2000).tx(tx).rejects();
    // burn not OP_RETURN, wrong burn asset/amount
    let mut tx = exercise_tx(true, START, 4, 4000, 2000, 10_000);
    tx.outputs[1].script = vec![0x5a];
    exercise(true, 4, 4000, 2000).tx(tx).rejects();
    let mut tx = exercise_tx(true, START, 4, 4000, 2000, 10_000);
    tx.outputs[1].asset = GRANTOR;
    exercise(true, 4, 4000, 2000).tx(tx).rejects();
    // settlement payment: wrong script / asset / amount
    let mut tx = exercise_tx(true, START, 4, 4000, 2000, 10_000);
    tx.outputs[2].script = vec![0x5a];
    exercise(true, 4, 4000, 2000).tx(tx).rejects();
    let mut tx = exercise_tx(true, START, 4, 4000, 2000, 10_000);
    tx.outputs[2].asset = COLLATERAL;
    exercise(true, 4, 4000, 2000).tx(tx).rejects();
    let mut tx = exercise_tx(false, START, 10, 10_000, 5000, 10_000);
    tx.outputs[1].amount = 4999;
    exercise(false, 10, 10_000, 5000).tx(tx).rejects();
    // must execute at input 0
    exercise(true, 4, 4000, 2000).tx(Tx { index: 1, ..exercise_tx(true, START, 4, 4000, 2000, 10_000) }).rejects();
}

#[test]
fn withdrawal_does_not_check_input_asset() {
    // helper deliberately does not compare input 0's asset with the nominal asset
    let mut tx = exercise_tx(true, START, 4, 4000, 2000, 10_000);
    tx.inputs[0].asset = [0x99; 32];
    exercise(true, 4, 4000, 2000).tx(tx).accepts();
}

#[test]
fn burn_accepts_bare_op_return() {
    // output_null_datum(i, 0) = Some(None) for a bare OP_RETURN
    let mut tx = exercise_tx(true, START, 4, 4000, 2000, 10_000);
    tx.outputs[1].script = vec![0x6a];
    exercise(true, 4, 4000, 2000).tx(tx).accepts();
}

// Settlement: Left(Right(Right((change, n, s))))
fn settle<'a>(change: bool, n: u64, s: u64) -> Spend<'a> {
    spend().witness("PATH", &format!("Left(Right(Right(({change}, {n}, {s}))))"))
}
fn settle_tx(change: bool, lt: u32, n: u64, s: u64, input_amount: u64) -> Tx {
    let mut outs = vec![];
    if change { outs.push(change_out(SETTLEMENT, input_amount - s)); }
    outs.push(burn(GRANTOR, n));
    outs.push(out(SETTLEMENT, s, vec![0x59]));
    tx_with(lt, inp(SETTLEMENT, input_amount, cov()), outs)
}

#[test]
fn settlement_accepts() {
    settle(true, 4, 2000).tx(settle_tx(true, START, 4, 2000, 5000)).accepts();
    settle(false, 10, 5000).tx(settle_tx(false, START, 10, 5000, 5000)).accepts();
}

#[test]
fn settlement_rejects() {
    settle(true, 4, 2000).tx(settle_tx(true, START - 1, 4, 2000, 5000)).rejects();
    settle(true, 4, 2001).tx(settle_tx(true, START, 4, 2001, 5000)).rejects();
    settle(false, 4, 2000).tx(settle_tx(false, START, 4, 2000, 5000)).rejects();
    let mut tx = settle_tx(true, START, 4, 2000, 5000);
    tx.outputs[0].asset = COLLATERAL; // change must be settlement asset
    settle(true, 4, 2000).tx(tx).rejects();
    let mut tx = settle_tx(true, START, 4, 2000, 5000);
    tx.outputs[1].asset = OPTION;
    settle(true, 4, 2000).tx(tx).rejects();
    let mut tx = settle_tx(false, START, 10, 5000, 5000);
    tx.outputs[0].script = vec![0x5a];
    settle(false, 10, 5000).tx(tx).rejects();
}

// Expiry: Right(Left((change, n, c)))
fn expiry<'a>(change: bool, n: u64, c: u64) -> Spend<'a> {
    spend().witness("PATH", &format!("Right(Left(({change}, {n}, {c})))"))
}
fn grantor_burn_tx(change: bool, lt: u32, n: u64, c: u64, input_amount: u64) -> Tx {
    let mut outs = vec![];
    if change { outs.push(change_out(COLLATERAL, input_amount - c)); }
    outs.push(burn(GRANTOR, n));
    outs.push(out(COLLATERAL, c, vec![0x59]));
    tx_with(lt, inp(COLLATERAL, input_amount, cov()), outs)
}

#[test]
fn expiry_accepts() {
    expiry(true, 4, 4000).tx(grantor_burn_tx(true, EXPIRY, 4, 4000, 10_000)).accepts();
    expiry(false, 10, 10_000).tx(grantor_burn_tx(false, EXPIRY, 10, 10_000, 10_000)).accepts();
}

#[test]
fn expiry_rejects() {
    expiry(true, 4, 4000).tx(grantor_burn_tx(true, EXPIRY - 1, 4, 4000, 10_000)).rejects();
    expiry(true, 4, 4000).tx(grantor_burn_tx(true, START, 4, 4000, 10_000)).rejects();
    expiry(true, 4, 4500).tx(grantor_burn_tx(true, EXPIRY, 4, 4500, 10_000)).rejects();
    expiry(false, 4, 4000).tx(grantor_burn_tx(false, EXPIRY, 4, 4000, 10_000)).rejects();
    let mut tx = grantor_burn_tx(true, EXPIRY, 4, 4000, 10_000);
    tx.outputs[1].amount = 3;
    expiry(true, 4, 4000).tx(tx).rejects();
    let mut tx = grantor_burn_tx(true, EXPIRY, 4, 4000, 10_000);
    tx.outputs[1].script = vec![0x5a];
    expiry(true, 4, 4000).tx(tx).rejects();
}

// Cancellation: Right(Right((change, n, c)))
fn cancel<'a>(change: bool, n: u64, c: u64) -> Spend<'a> {
    spend().witness("PATH", &format!("Right(Right(({change}, {n}, {c})))"))
}
fn cancel_tx(change: bool, lt: u32, n: u64, c: u64, input_amount: u64) -> Tx {
    let mut outs = vec![];
    if change { outs.push(change_out(COLLATERAL, input_amount - c)); }
    outs.push(burn(OPTION, n));
    outs.push(burn(GRANTOR, n));
    outs.push(out(COLLATERAL, c, vec![0x59]));
    tx_with(lt, inp(COLLATERAL, input_amount, cov()), outs)
}

#[test]
fn cancellation_accepts() {
    // no time condition: locktime 0
    cancel(true, 4, 4000).tx(cancel_tx(true, 0, 4, 4000, 10_000)).accepts();
    cancel(false, 10, 10_000).tx(cancel_tx(false, 0, 10, 10_000, 10_000)).accepts();
}

#[test]
fn cancellation_rejects() {
    cancel(true, 4, 3999).tx(cancel_tx(true, 0, 4, 3999, 10_000)).rejects();
    cancel(false, 4, 4000).tx(cancel_tx(false, 0, 4, 4000, 10_000)).rejects();
    let mut tx = cancel_tx(true, 0, 4, 4000, 10_000);
    tx.outputs.swap(1, 2); // burns in the wrong order
    cancel(true, 4, 4000).tx(tx).rejects();
    let mut tx = cancel_tx(true, 0, 4, 4000, 10_000);
    tx.outputs[2].script = vec![0x5a];
    cancel(true, 4, 4000).tx(tx).rejects();
    let mut tx = cancel_tx(false, 0, 10, 10_000, 10_000);
    tx.outputs[0].amount = 9;
    cancel(false, 10, 10_000).tx(tx).rejects();
    let mut tx = cancel_tx(true, 0, 4, 4000, 10_000);
    tx.inputs[0].amount = 9_999; // change no longer matches input - c
    cancel(true, 4, 4000).tx(tx).rejects();
    cancel(true, 4, 4000).tx(Tx { index: 1, ..cancel_tx(true, 0, 4, 4000, 10_000) }).rejects();
}

#[test]
fn branches_do_not_cross() {
    // an exercise transaction is not a valid cancellation (no grantor burn at output 2)
    cancel(true, 4, 4000).tx(exercise_tx(true, START, 4, 4000, 2000, 10_000)).rejects();
    // a settlement-claim witness does not authorize collateral release under expiry rules
    expiry(true, 4, 4000).tx(settle_tx(true, EXPIRY, 4, 2000, 5000)).rejects();
}
