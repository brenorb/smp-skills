//! Independent (Rust) computation of the state script S(a, d) for a program commitment.
use super::{compile, sha256};
use simplex::simplicityhl::simplicity::{Cmr, bitcoin::secp256k1};
use simplex::simplicityhl::{Arguments, Value, WitnessNameToValueMap};
use std::collections::HashMap;

const INTERNAL_KEY: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

/// CMR of `source` instantiated with literal `params`.
pub fn cmr_for(source: &str, params: &HashMap<String, String>) -> Cmr {
    let template = compile(source).expect("compiles");
    let mut args = HashMap::new();
    for (name, ty) in template.parameters().iter() {
        let text = params.get(name.as_str()).unwrap_or_else(|| panic!("missing {}", name.as_str()));
        args.insert(name.clone(), Value::parse_from_str(text, ty).expect("param literal"));
    }
    let program = template.instantiate(Arguments::from_map(args), false).expect("instantiate");
    program.commit().cmr()
}

fn tagged(tag: &str, data: &[u8]) -> [u8; 32] {
    let t = sha256(tag.as_bytes());
    sha256(&[&t[..], &t[..], data].concat())
}

pub fn tapdata_leaf(value: &[u8; 32]) -> [u8; 32] {
    tagged("TapData", value)
}

fn branch(a: [u8; 32], b: [u8; 32]) -> [u8; 32] {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    tagged("TapBranch/elements", &[lo, hi].concat())
}

pub fn be32(v: u64) -> [u8; 32] {
    let mut out = [0u8; 32];
    out[24..].copy_from_slice(&v.to_be_bytes());
    out
}

pub fn branch_hash(a: [u8; 32], b: [u8; 32]) -> [u8; 32] { branch(a, b) }

pub fn leaf_hash(cmr: Cmr) -> [u8; 32] {
    let mut leaf_data = vec![0xbe, 32];
    leaf_data.extend_from_slice(cmr.as_ref());
    tagged("TapLeaf/elements", &leaf_data)
}

pub fn tweak_x(root: [u8; 32]) -> [u8; 32] {
    let internal = hex::decode(INTERNAL_KEY).unwrap();
    let tweak = tagged("TapTweak/elements", &[internal.clone(), root.to_vec()].concat());
    let secp = secp256k1::Secp256k1::new();
    let key = secp256k1::XOnlyPublicKey::from_slice(&internal).unwrap();
    let scalar = secp256k1::Scalar::from_be_bytes(tweak).unwrap();
    let (tweaked, _) = key.add_tweak(&secp, &scalar).unwrap();
    tweaked.serialize()
}

/// scriptPubKey bytes 0x51 0x20 || tweaked_x for state (a, d).
pub fn state_spk(cmr: Cmr, a: bool, d: u64) -> Vec<u8> {
    let leaf = leaf_hash(cmr);
    let root = branch(branch(leaf, tapdata_leaf(&be32(a as u64))), tapdata_leaf(&be32(d)));
    [vec![0x51, 0x20], tweak_x(root).to_vec()].concat()
}

/// SHA256 of scriptPubKey bytes (what the script-hash jets return).
pub fn spk_hash(spk: &[u8]) -> [u8; 32] {
    sha256(spk)
}
