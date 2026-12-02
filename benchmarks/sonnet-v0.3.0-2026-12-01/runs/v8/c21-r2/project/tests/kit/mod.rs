//! Test kit: deployment parameters and an independent (Rust) model of the state script S(a, d).
#![allow(dead_code)]
use crate::common::{Input, Output, Spend, compile, sha256};
use simplex::simplicityhl::simplicity::bitcoin::secp256k1;
use simplex::simplicityhl::{Arguments, Value, WitnessNameToValueMap};
use std::collections::HashMap;

pub const TAPKEY: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
pub const C: u64 = 1000;
pub const P: u64 = 1000;
pub const R: u64 = 1000; // I = 100, T = 1100, Q(I) = 10
pub const E: u32 = 1000;

pub fn id(n: u8) -> [u8; 32] {
    [n; 32]
}
pub const CA: u8 = 1;
pub const PA: u8 = 2;
pub const BN: u8 = 3;
pub const LN: u8 = 4;

pub fn plain(n: u8) -> Vec<u8> {
    [vec![0x51, 0x20], vec![n; 32]].concat()
}
pub const PH: u8 = 10;
pub const LA: u8 = 11;
pub const LF: u8 = 12;
pub const FA: u8 = 13;
pub const FF: u8 = 14;

pub fn hex32(b: &[u8]) -> String {
    format!("0x{}", hex::encode(b))
}

pub fn params() -> Vec<(&'static str, String)> {
    vec![
        ("CA", hex32(&id(CA))),
        ("C", C.to_string()),
        ("PA", hex32(&id(PA))),
        ("P", P.to_string()),
        ("R", R.to_string()),
        ("E", E.to_string()),
        ("BN", hex32(&id(BN))),
        ("LN", hex32(&id(LN))),
        ("PH", hex32(&sha256(&plain(PH)))),
        ("LA", hex32(&sha256(&plain(LA)))),
        ("LF", hex32(&sha256(&plain(LF)))),
        ("FA", hex32(&sha256(&plain(FA)))),
        ("FF", hex32(&sha256(&plain(FF)))),
    ]
}

pub fn with_params<'a>(mut s: Spend<'a>) -> Spend<'a> {
    for (n, v) in params() {
        s = s.param(n, &v);
    }
    s
}

/// CMR of `source` instantiated with the deployment parameters.
pub fn cmr(source: &str) -> Vec<u8> {
    let template = compile(source).unwrap();
    let all = params();
    let mut args = HashMap::new();
    for (name, ty) in template.parameters().iter() {
        let text = &all.iter().find(|(n, _)| *n == name.as_str()).unwrap().1;
        args.insert(name.clone(), Value::parse_from_str(text, ty).unwrap());
    }
    let program = template.instantiate(Arguments::from_map(args), false).unwrap();
    let cmr = program.commit().cmr();
    AsRef::<[u8]>::as_ref(&cmr).to_vec()
}

fn tagged(tag: &str, data: &[u8]) -> [u8; 32] {
    let t = sha256(tag.as_bytes());
    sha256(&[t.as_slice(), t.as_slice(), data].concat())
}
fn branch(a: [u8; 32], b: [u8; 32]) -> [u8; 32] {
    let (x, y) = if a <= b { (a, b) } else { (b, a) };
    tagged("TapBranch/elements", &[x, y].concat())
}
fn data_leaf(v: u64) -> [u8; 32] {
    let mut be = [0u8; 32];
    be[24..].copy_from_slice(&v.to_be_bytes());
    tagged("TapData", &be)
}

/// S(a, d) as scriptPubKey bytes for the program whose CMR is `cmr`.
pub fn state(cmr: &[u8], active: bool, d: u64) -> Vec<u8> {
    let leaf = tagged("TapLeaf/elements", &[&[0xbe, 0x20], cmr].concat());
    let root = branch(branch(leaf, data_leaf(active as u64)), data_leaf(d));
    let internal = hex::decode(TAPKEY).unwrap();
    let tweak = tagged("TapTweak/elements", &[internal.as_slice(), root.as_slice()].concat());
    let key = secp256k1::XOnlyPublicKey::from_slice(&internal).unwrap();
    let scalar = secp256k1::Scalar::from_be_bytes(tweak).unwrap();
    let (tweaked, _) = key.add_tweak(&secp256k1::Secp256k1::new(), &scalar).unwrap();
    [vec![0x51, 0x20], tweaked.serialize().to_vec()].concat()
}

pub fn inp(asset: u8, amount: u64, script: Vec<u8>) -> Input {
    Input { asset: id(asset), amount, script, ..Default::default() }
}
pub fn out(asset: u8, amount: u64, script: Vec<u8>) -> Output {
    Output { asset: id(asset), amount, script }
}
pub fn burn(asset: u8, amount: u64) -> Output {
    Output { asset: id(asset), amount, script: vec![0x6a, 0x04, 1, 2, 3, 4] }
}
