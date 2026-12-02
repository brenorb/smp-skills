mod common;
use common::{Input, Output, Spend, Tx};
use simplex::simplicityhl::elements::secp256k1_zkp::{Generator, PedersenCommitment, Secp256k1, Tag, Tweak};
use simplex::simplicityhl::elements::{Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");

fn h(b: u8) -> String {
    format!("0x{}", format!("{:02x}", b).repeat(32))
}
fn sc(x: u8) -> String {
    format!("0x{}{:02x}", "00".repeat(31), x)
}

fn commit(token: u8, abf: u8, vbf: u8, flip: bool) -> (confidential::Asset, confidential::Value) {
    let secp = Secp256k1::new();
    let (mut a, mut v) = ([0u8; 32], [0u8; 32]);
    a[31] = abf;
    v[31] = vbf;
    let gn = Generator::new_blinded(&secp, Tag::from([token; 32]), Tweak::from_slice(&a).unwrap());
    let pc = PedersenCommitment::new(&secp, 1, Tweak::from_slice(&v).unwrap(), gn);
    let (mut g, mut p) = (gn.serialize().to_vec(), pc.serialize().to_vec());
    if flip {
        g[0] ^= 1; // 0x0a <-> 0x0b : negated y
        p[0] ^= 1; // 0x08 <-> 0x09
    }
    (
        confidential::Asset::from_commitment(&g).unwrap(),
        confidential::Value::from_commitment(&p).unwrap(),
    )
}

// input 0 (option token): abf 5 vbf 7 ; output 0: abf 9 vbf 11
fn edit_ok(t: &mut Transaction, u: &mut Vec<ElementsUtxo>) {
    let (a, v) = commit(0x55, 5, 7, false);
    u[0].asset = a;
    u[0].value = v;
    let (a, v) = commit(0x55, 9, 11, false);
    t.output[0].asset = a;
    t.output[0].value = v;
}
fn edit_flipped(t: &mut Transaction, u: &mut Vec<ElementsUtxo>) {
    let (a, v) = commit(0x55, 5, 7, true);
    u[0].asset = a;
    u[0].value = v;
    let (a, v) = commit(0x55, 9, 11, true);
    t.output[0].asset = a;
    t.output[0].value = v;
}
fn edit_wrong_token(t: &mut Transaction, u: &mut Vec<ElementsUtxo>) {
    edit_ok(t, u);
    let (a, v) = commit(0x66, 9, 11, false);
    t.output[0].asset = a;
    t.output[0].value = v;
}
fn edit_mixed(t: &mut Transaction, u: &mut Vec<ElementsUtxo>) {
    edit_ok(t, u);
    // explicit asset with confidential value
    t.output[0].asset = confidential::Asset::Explicit(
        simplex::simplicityhl::elements::AssetId::from_byte_array([0x55; 32]),
    );
}
fn edit_value_two(t: &mut Transaction, u: &mut Vec<ElementsUtxo>) {
    edit_ok(t, u);
    // value commitment to amount 2 under same blinding: asset gen from abf 9
    let secp = Secp256k1::new();
    let (mut a, mut v) = ([0u8; 32], [0u8; 32]);
    a[31] = 9;
    v[31] = 11;
    let gn = Generator::new_blinded(&secp, Tag::from([0x55; 32]), Tweak::from_slice(&a).unwrap());
    let pc = PedersenCommitment::new(&secp, 2, Tweak::from_slice(&v).unwrap(), gn);
    t.output[0].value = confidential::Value::from_commitment(&pc.serialize()).unwrap();
}

fn id(x: u8) -> [u8; 32] {
    [x; 32]
}
fn out(asset: u8, amount: u64, script: u8) -> Output {
    Output { asset: id(asset), amount, script: vec![script] }
}
fn fund_tx(edit: Option<fn(&mut Transaction, &mut Vec<ElementsUtxo>)>) -> Tx {
    let tok = |a: u8| Input { asset: id(a), amount: 1, script: vec![0x51], issuance: Some(3), ..Default::default() };
    let mut i1 = tok(0x66);
    i1.txid = [0x0b; 32];
    Tx {
        inputs: vec![tok(0x55), i1],
        outputs: vec![
            out(0x55, 1, 0x51),
            out(0x66, 1, 0x51),
            out(0x11, 30, 0x51),
            out(0x33, 3, 0xa1),
            out(0x44, 3, 0xa2),
            Output::fee(1),
        ],
        edit,
        ..Default::default()
    }
}
fn spend<'a>(w: &str) -> Spend<'a> {
    Spend::new(SOURCE)
        .param("START_TIME", "500001000")
        .param("EXPIRY_TIME", "500002000")
        .param("COLLATERAL_ASSET_ID", &h(0x11))
        .param("SETTLEMENT_ASSET_ID", &h(0x22))
        .param("OPTION_ASSET_ID", &h(0x33))
        .param("GRANTOR_ASSET_ID", &h(0x44))
        .param("OPTION_REISSUANCE_TOKEN_ID", &h(0x55))
        .param("GRANTOR_REISSUANCE_TOKEN_ID", &h(0x66))
        .param("COLLATERAL_PER_CONTRACT", "10")
        .param("SETTLEMENT_PER_CONTRACT", "20")
        .witness("PATH", w)
}
fn wit(ia: u8, iv: u8, oa: u8, ov: u8) -> String {
    let z = sc(0);
    format!(
        "Left(Left((60, {}, {}, {z}, {z}, {}, {}, {z}, {z})))",
        sc(ia), sc(iv), sc(oa), sc(ov)
    )
}

#[test]
fn confidential_reissuance_accepts() {
    spend(&wit(5, 7, 9, 11)).tx(fund_tx(Some(edit_ok))).accepts();
}
#[test]
fn confidential_negated_y_accepted() {
    spend(&wit(5, 7, 9, 11)).tx(fund_tx(Some(edit_flipped))).accepts();
}
#[test]
fn confidential_rejections() {
    // wrong blinding factors (each of four)
    spend(&wit(6, 7, 9, 11)).tx(fund_tx(Some(edit_ok))).rejects();
    spend(&wit(5, 8, 9, 11)).tx(fund_tx(Some(edit_ok))).rejects();
    spend(&wit(5, 7, 10, 11)).tx(fund_tx(Some(edit_ok))).rejects();
    spend(&wit(5, 7, 9, 12)).tx(fund_tx(Some(edit_ok))).rejects();
    // commitment to another token / another amount / mixed explicit+confidential
    spend(&wit(5, 7, 9, 11)).tx(fund_tx(Some(edit_wrong_token))).rejects();
    spend(&wit(5, 7, 9, 11)).tx(fund_tx(Some(edit_value_two))).rejects();
    spend(&wit(5, 7, 9, 11)).tx(fund_tx(Some(edit_mixed))).rejects();
    // confidential commitments with witness zeros (explicit-style witness) reject
    spend(&wit(0, 0, 0, 0)).tx(fund_tx(Some(edit_ok))).rejects();
}
