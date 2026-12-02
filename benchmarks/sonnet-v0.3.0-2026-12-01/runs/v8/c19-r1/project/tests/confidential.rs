mod common;
use common::{Input, Output, Spend, Tx};
use simplex::simplicityhl::elements::secp256k1_zkp::{Generator, PedersenCommitment, Secp256k1, Tag, Tweak};
use simplex::simplicityhl::elements::{confidential, AssetId};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;
use simplex::simplicityhl::elements::Transaction;

const OPT_TOKEN: u8 = 0x21;
const GRA_TOKEN: u8 = 0x22;
const COLL: u8 = 0x31;
const SETT: u8 = 0x32;
const OPT: u8 = 0x41;
const GRA: u8 = 0x42;

fn h(b: u8) -> String {
    format!("0x{}", hex::encode([b; 32]))
}

fn tweak(k: u8) -> Tweak {
    let mut b = [0u8; 32];
    b[31] = k;
    Tweak::from_slice(&b).unwrap()
}

/// Commitments for a token with amount 1: A = H(token)+abf*G, V = 1*A + vbf*G.
fn commit(token: u8, abf: u8, vbf: u8, flip_asset: bool, flip_value: bool) -> (confidential::Asset, confidential::Value) {
    let secp = Secp256k1::new();
    let tag = Tag::from([token; 32]);
    let g = Generator::new_blinded(&secp, tag, tweak(abf));
    let v = PedersenCommitment::new(&secp, 1, tweak(vbf), g);
    let mut gb = g.serialize();
    let mut vb = v.serialize();
    if flip_asset {
        gb[0] ^= 1;
    }
    if flip_value {
        vb[0] ^= 1;
    }
    (
        confidential::Asset::Confidential(Generator::from_slice(&gb).unwrap()),
        confidential::Value::Confidential(PedersenCommitment::from_slice(&vb).unwrap()),
    )
}

fn set_in(u: &mut Vec<ElementsUtxo>, i: usize, c: (confidential::Asset, confidential::Value)) {
    u[i].asset = c.0;
    u[i].value = c.1;
}
fn set_out(t: &mut Transaction, i: usize, c: (confidential::Asset, confidential::Value)) {
    t.output[i].asset = c.0;
    t.output[i].value = c.1;
}

// blinding factors: in option (11,12), in grantor (13,14), out option (15,16), out grantor (17,18)
fn all_confidential(t: &mut Transaction, u: &mut Vec<ElementsUtxo>) {
    set_in(u, 0, commit(OPT_TOKEN, 11, 12, false, false));
    set_in(u, 1, commit(GRA_TOKEN, 13, 14, false, false));
    set_out(t, 0, commit(OPT_TOKEN, 15, 16, false, false));
    set_out(t, 1, commit(GRA_TOKEN, 17, 18, false, false));
}
fn negated(t: &mut Transaction, u: &mut Vec<ElementsUtxo>) {
    set_in(u, 0, commit(OPT_TOKEN, 11, 12, true, true));
    set_in(u, 1, commit(GRA_TOKEN, 13, 14, true, false));
    set_out(t, 0, commit(OPT_TOKEN, 15, 16, false, true));
    set_out(t, 1, commit(GRA_TOKEN, 17, 18, true, true));
}
fn mixed_inputs_explicit_out(t: &mut Transaction, u: &mut Vec<ElementsUtxo>) {
    // inputs confidential, outputs stay explicit
    let _ = t;
    set_in(u, 0, commit(OPT_TOKEN, 11, 12, false, false));
    set_in(u, 1, commit(GRA_TOKEN, 13, 14, false, false));
}
fn wrong_token(t: &mut Transaction, u: &mut Vec<ElementsUtxo>) {
    all_confidential(t, u);
    set_in(u, 0, commit(GRA_TOKEN, 11, 12, false, false));
}
fn explicit_asset_conf_value(t: &mut Transaction, u: &mut Vec<ElementsUtxo>) {
    all_confidential(t, u);
    u[0].asset = confidential::Asset::Explicit(AssetId::from_byte_array([OPT_TOKEN; 32]));
}
fn conf_asset_explicit_value(t: &mut Transaction, u: &mut Vec<ElementsUtxo>) {
    all_confidential(t, u);
    u[1].value = confidential::Value::Explicit(1);
}
fn value_for_other_amount(t: &mut Transaction, u: &mut Vec<ElementsUtxo>) {
    // value commitment hides amount 2, not 1
    all_confidential(t, u);
    let secp = Secp256k1::new();
    let g = Generator::new_blinded(&secp, Tag::from([OPT_TOKEN; 32]), tweak(15));
    t.output[0].value = confidential::Value::Confidential(PedersenCommitment::new(&secp, 2, tweak(16), g));
}
fn bad_asset_x(t: &mut Transaction, u: &mut Vec<ElementsUtxo>) {
    all_confidential(t, u);
    // commit with a different abf than the witness says
    set_out(t, 1, commit(GRA_TOKEN, 99, 18, false, false));
}

fn out(asset: u8, amount: u64, script: u8) -> Output {
    Output { asset: [asset; 32], amount, script: vec![script] }
}
fn inp(asset: u8, amount: u64, script: u8) -> Input {
    Input { asset: [asset; 32], amount, script: vec![script], issuance: Some(5), ..Default::default() }
}

fn base() -> Tx {
    Tx {
        inputs: vec![inp(OPT_TOKEN, 1, 0x51), inp(GRA_TOKEN, 1, 0x51)],
        outputs: vec![
            out(OPT_TOKEN, 1, 0x51),
            out(GRA_TOKEN, 1, 0x51),
            out(COLL, 500, 0x51),
            out(OPT, 5, 0x60),
            out(GRA, 5, 0x61),
            Output::fee(1_000),
        ],
        ..Default::default()
    }
}

fn spend<'a>(w: &str) -> Spend<'a> {
    Spend::new(simplex_contract::artifacts::contract::ContractProgram::SOURCE)
        .param("START_TIME", "1700000000")
        .param("EXPIRY_TIME", "1800000000")
        .param("COLLATERAL_ASSET", &h(COLL))
        .param("SETTLEMENT_ASSET", &h(SETT))
        .param("OPTION_ASSET", &h(OPT))
        .param("GRANTOR_ASSET", &h(GRA))
        .param("OPTION_TOKEN", &h(OPT_TOKEN))
        .param("GRANTOR_TOKEN", &h(GRA_TOKEN))
        .param("COLLATERAL_PER_CONTRACT", "100")
        .param("SETTLEMENT_PER_CONTRACT", "50")
        .witness("PATH", w)
}

const W: &str = "Left(Left((250, 11, 12, 13, 14, 15, 16, 17, 18)))";

#[test]
fn confidential_positions_accept() {
    spend(W).tx(Tx { edit: Some(all_confidential), ..base() }).accepts();
}

#[test]
fn confidential_inputs_explicit_outputs_accept_with_independent_factors() {
    spend(W).tx(Tx { edit: Some(mixed_inputs_explicit_out), ..base() }).accepts();
}

#[test]
fn confidential_negated_y_accepts() {
    spend(W).tx(Tx { edit: Some(negated), ..base() }).accepts();
}

#[test]
fn confidential_rejections() {
    let tx = |f: fn(&mut Transaction, &mut Vec<ElementsUtxo>)| Tx { edit: Some(f), ..base() };
    spend(W).tx(tx(wrong_token)).rejects();
    spend(W).tx(tx(explicit_asset_conf_value)).rejects();
    spend(W).tx(tx(conf_asset_explicit_value)).rejects();
    spend(W).tx(tx(value_for_other_amount)).rejects();
    spend(W).tx(tx(bad_asset_x)).rejects();
    // wrong witness blinding factors
    spend("Left(Left((250, 12, 12, 13, 14, 15, 16, 17, 18)))").tx(tx(all_confidential)).rejects();
    spend("Left(Left((250, 11, 13, 13, 14, 15, 16, 17, 18)))").tx(tx(all_confidential)).rejects();
    spend("Left(Left((250, 11, 12, 13, 14, 15, 16, 17, 19)))").tx(tx(all_confidential)).rejects();
    // swapped input/output blinding witness fields
    spend("Left(Left((250, 15, 16, 17, 18, 11, 12, 13, 14)))").tx(tx(all_confidential)).rejects();
}
