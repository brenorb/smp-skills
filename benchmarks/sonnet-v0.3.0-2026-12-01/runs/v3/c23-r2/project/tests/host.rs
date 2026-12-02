mod common;
use common::Spend;
use simplex::simplicityhl::{Arguments, Value, WitnessNameToValueMap};
use simplex_contract::host;
use std::collections::HashMap;

const CREATE: &str = include_str!("../simf/contract.simf");
const SWAP_A: &str = include_str!("../simf/swap_a.simf");
const REMOVE_A: &str = include_str!("../simf/remove_a.simf");
const SWAP_B: &str = include_str!("../simf/swap_b.simf");
const REMOVE_B: &str = include_str!("../simf/remove_b.simf");
const LP_ADD: &str = include_str!("../simf/lp_add.simf");
const LP_REMOVE: &str = include_str!("../simf/lp_remove.simf");

fn params() -> HashMap<&'static str, String> {
    let l = 2_000_000_000_000_000u64.to_string();
    let mut m = HashMap::new();
    for (k, v) in [
        ("ASSET0", format!("0x{}", "a0".repeat(32))), ("ASSET1", format!("0x{}", "a1".repeat(32))),
        ("LP_ASSET", format!("0x{}", "1b".repeat(32))), ("PREMINT", l),
        ("N", "997".into()), ("D", "1000".into()), ("F", "3".into()),
        ("INPUT_A", "0".into()), ("INPUT_B", "1".into()), ("INPUT_LP", "2".into()),
        ("INPUT_USER_LP", "3".into()), ("OUTPUT_A", "0".into()), ("OUTPUT_B", "1".into()),
        ("OUTPUT_LP", "2".into()), ("ISSUANCE_INPUT", "0".into()),
    ] {
        m.insert(k, v);
    }
    m
}

fn cmr(source: &str) -> [u8; 32] {
    let template = common::compile(source).unwrap();
    let p = params();
    let mut args = HashMap::new();
    for (name, ty) in template.parameters().iter() {
        let v = Value::parse_from_str(&p[name.as_str()], ty).unwrap();
        args.insert(name.clone(), v);
    }
    let program = template.instantiate(Arguments::from_map(args), false).unwrap();
    program.commit().cmr().to_byte_array()
}

const CHECK: &str = r#"
fn main() {
    let leaf_a: u256 = jet::build_tapleaf_simplicity(param::CMR_A);
    let leaf_b: u256 = jet::build_tapleaf_simplicity(param::CMR_B);
    assert!(jet::eq_256(leaf_a, param::LEAF_A));
    assert!(jet::eq_256(leaf_b, param::LEAF_B));
    let root: u256 = jet::build_tapbranch(leaf_a, leaf_b);
    assert!(jet::eq_256(root, param::ROOT));
    let key: u256 = jet::build_taptweak(param::INTERNAL, root);
    assert!(jet::eq_256(key, param::KEY));
    let single: u256 = jet::build_taptweak(param::INTERNAL, leaf_a);
    assert!(jet::eq_256(single, param::SINGLE_KEY));
}
"#;

fn h(b: &[u8]) -> String { format!("0x{}", hex::encode(b)) }

/// Cross-check the Rust host construction against the native Simplicity tap jets.
fn check_pair(a: &str, b: &str) -> Vec<u8> {
    let (ca, cb) = (cmr(a), cmr(b));
    let (la, lb) = (host::leaf_hash(ca), host::leaf_hash(cb));
    let root = host::branch_hash(la, lb);
    let script = host::two_leaf_script(ca, cb);
    let single = host::single_leaf_script(ca);
    assert_eq!(&script[..2], &[0x51, 0x20]);
    Spend::new(CHECK)
        .param("CMR_A", &h(&ca)).param("CMR_B", &h(&cb))
        .param("LEAF_A", &h(&la)).param("LEAF_B", &h(&lb)).param("ROOT", &h(&root))
        .param("INTERNAL", &format!("0x{}", host::INTERNAL_KEY))
        .param("KEY", &h(&script[2..])).param("SINGLE_KEY", &h(&single[2..]))
        .accepts();
    // Swapped order gives the same canonical branch.
    assert_eq!(host::two_leaf_script(cb, ca), script);
    println!("script = {} hash = {}", hex::encode(&script), hex::encode(host::script_hash(&script)));
    script
}

#[test]
fn host_scripts_match_native_tap_jets() {
    let a = check_pair(SWAP_A, REMOVE_A);
    let b = check_pair(SWAP_B, REMOVE_B);
    let lp = check_pair(LP_ADD, LP_REMOVE);
    assert!(a != b && b != lp && a != lp);
    let create = host::single_leaf_script(cmr(CREATE));
    println!("creation script = {}", hex::encode(&create));
    assert!(create != a);
}
