//! Host construction: Taproot scripts from Simplicity CMR leaves (leaf version 0xBE),
//! deterministic LP asset ID, host amount calculators, and end-to-end transactions in which
//! every companion predicate executes against the same transaction.
mod common;
use common::{Input, Output, Spend, Tx};
use simplex::simplicityhl::elements::{self, secp256k1_zkp as secp};
use simplex::simplicityhl::elements::taproot::{LeafVersion, TaprootBuilder};
use simplex::simplicityhl::{Arguments, Value, WitnessNameToValueMap};
use std::collections::HashMap;

const CREATION: &str = include_str!("../simf/contract.simf");
const POOL_A_SWAP: &str = include_str!("../simf/pool_a_swap.simf");
const POOL_B_SWAP: &str = include_str!("../simf/pool_b_swap.simf");
const POOL_A_REMOVE: &str = include_str!("../simf/pool_a_remove.simf");
const POOL_B_REMOVE: &str = include_str!("../simf/pool_b_remove.simf");
const LP_ADD: &str = include_str!("../simf/lp_add.simf");
const LP_REMOVE: &str = include_str!("../simf/lp_remove.simf");

const INTERNAL_KEY: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
const L: u64 = 2_000_000_000_000_000;
const A0: [u8; 32] = [0xa0; 32];
const A1: [u8; 32] = [0xb1; 32];
const FEE_ASSET: [u8; 32] = [0xfe; 32];
const N: u64 = 997;
const D: u64 = 1000;

fn hex32(b: [u8; 32]) -> String { format!("0x{}", hex::encode(b)) }

struct Deployment { lp: [u8; 32] }
impl Deployment {
    fn params(&self) -> HashMap<&'static str, String> {
        let mut p = HashMap::new();
        p.insert("ASSET0", hex32(A0));
        p.insert("ASSET1", hex32(A1));
        p.insert("LP_ASSET", hex32(self.lp));
        p.insert("FEE_NUM", N.to_string());
        p.insert("FEE_DEN", D.to_string());
        p.insert("FEE_DIFF", (D - N).to_string()); // host sets F = D - N
        for (k, v) in [("IN_A", "0"), ("IN_B", "1"), ("IN_LP", "2"), ("IN_USER_LP", "3"), ("OUT_A", "0"), ("OUT_B", "1"), ("OUT_LP", "2")] {
            p.insert(k, v.to_string());
        }
        p
    }
    fn spend<'a>(&self, src: &str) -> Spend<'a> {
        self.params().into_iter().fold(Spend::new(src), |s, (k, v)| s.param(k, &v))
    }
    fn cmr(&self, src: &str) -> [u8; 32] {
        let template = common::compile(src).unwrap();
        let params = self.params();
        let mut args = HashMap::new();
        for (name, ty) in template.parameters().iter() {
            let text = &params[name.as_str()];
            args.insert(name.clone(), Value::parse_from_str(text, ty).unwrap());
        }
        let program = template.instantiate(Arguments::from_map(args), false).unwrap();
        program.commit().cmr().to_byte_array()
    }
}

// ------------------------------------------------------------------ host construction

fn leaf_version() -> LeafVersion { LeafVersion::from_u8(0xbe).unwrap() }
fn leaf_script(cmr: [u8; 32]) -> elements::Script { elements::Script::from(cmr.to_vec()) }
fn internal_key() -> secp::XOnlyPublicKey { INTERNAL_KEY.parse().unwrap() }

/// tr(internal_key, leaves) with leaves at the given depths; returns (script_pubkey, spend info).
fn taproot(leaves: &[(u8, [u8; 32])]) -> (Vec<u8>, elements::taproot::TaprootSpendInfo) {
    let secp = secp::Secp256k1::new();
    let builder = leaves.iter().fold(TaprootBuilder::new(), |b, (depth, cmr)| {
        b.add_leaf_with_ver(*depth as usize, leaf_script(*cmr), leaf_version()).unwrap()
    });
    let info = builder.finalize(&secp, internal_key()).unwrap();
    let tweaked = info.output_key().into_inner().serialize();
    ([vec![0x51, 0x20], tweaked.to_vec()].concat(), info)
}

struct Scripts { creation: Vec<u8>, pool_a: Vec<u8>, pool_b: Vec<u8>, lp: Vec<u8> }
fn scripts(dep: &Deployment) -> Scripts {
    Scripts {
        creation: taproot(&[(0, dep.cmr(CREATION))]).0,
        pool_a: taproot(&[(1, dep.cmr(POOL_A_SWAP)), (1, dep.cmr(POOL_A_REMOVE))]).0,
        pool_b: taproot(&[(1, dep.cmr(POOL_B_SWAP)), (1, dep.cmr(POOL_B_REMOVE))]).0,
        lp: taproot(&[(1, dep.cmr(LP_ADD)), (1, dep.cmr(LP_REMOVE))]).0,
    }
}

/// Standard Elements issuance: entropy from the outpoint with a zero contract hash.
fn lp_asset_id(txid: [u8; 32], vout: u32) -> [u8; 32] {
    let outpoint = elements::OutPoint { txid: elements::Txid::from_byte_array(txid), vout };
    // new_issuance = from_entropy(generic issuance entropy(outpoint, contract hash))
    elements::AssetId::new_issuance(outpoint, elements::ContractHash::from_byte_array([0; 32])).to_byte_array()
}

fn isqrt(x: u64) -> u64 {
    let mut r = (x as f64).sqrt() as u64;
    while (r as u128) * (r as u128) > x as u128 { r -= 1; }
    while ((r + 1) as u128) * ((r + 1) as u128) <= x as u128 { r += 1; }
    r
}
/// Host creation: sqrt of the *wrapping* u64 deposit product.
fn host_initial_lp(d0: u64, d1: u64) -> u64 { isqrt(d0.wrapping_mul(d1)) }
/// Host swap (substitutes N=D=1 if either is zero). Uses u128; panics beyond 128 bits.
fn host_swap_out(r_in: u64, r_out: u64, amount_in: u64, n: u64, d: u64) -> u64 {
    let (n, d) = if n == 0 || d == 0 { (1, 1) } else { (n, d) };
    let num = (r_out as u128).checked_mul(amount_in as u128).unwrap().checked_mul(n as u128).unwrap();
    let den = (r_in as u128) * (d as u128) + (amount_in as u128) * (n as u128);
    (num / den) as u64
}
/// Host add: wrapping u64 products before division.
fn host_add(r0: u64, r1: u64, deposit0: u64, s: u64) -> (u64, u64) {
    (deposit0.wrapping_mul(r1) / r0, deposit0.wrapping_mul(s) / r0)
}
/// Host remove payouts: wrapping u64 products before division.
fn host_remove(r0: u64, r1: u64, b: u64, s: u64) -> (u64, u64) {
    (b.wrapping_mul(r0) / s, b.wrapping_mul(r1) / s)
}

fn user() -> Vec<u8> { vec![0x00, 0x14, 0x42] }
fn wallet_change() -> Vec<u8> { vec![0x00, 0x14, 0x43] }
fn inp(asset: [u8; 32], amount: u64, script: &[u8], vout: u32) -> Input {
    Input { asset, amount, script: script.to_vec(), txid: [0x33; 32], vout, ..Default::default() }
}
fn out(asset: [u8; 32], amount: u64, script: &[u8]) -> Output { Output { asset, amount, script: script.to_vec() } }
fn fee_and_change() -> [Output; 2] {
    [Output { asset: FEE_ASSET, amount: 500, script: vec![] }, out(FEE_ASSET, 9_500, &wallet_change())]
}

const CREATION_TXID: [u8; 32] = [0x44; 32];
fn deployment() -> Deployment { Deployment { lp: lp_asset_id(CREATION_TXID, 0) } }

#[test]
fn host_scripts_commit_to_cmr_leaves() {
    let dep = deployment();
    let s = scripts(&dep);
    for script in [&s.creation, &s.pool_a, &s.pool_b, &s.lp] {
        assert_eq!(script.len(), 34);
        assert_eq!(&script[..2], &[0x51, 0x20]);
    }
    let all = [&s.creation, &s.pool_a, &s.pool_b, &s.lp];
    for i in 0..4 { for j in i + 1..4 { assert_ne!(all[i], all[j]); } }
    // each leaf is provable under its two-leaf output key with leaf version 0xBE
    let secp = secp::Secp256k1::new();
    for (a, b) in [(POOL_A_SWAP, POOL_A_REMOVE), (POOL_B_SWAP, POOL_B_REMOVE), (LP_ADD, LP_REMOVE)] {
        let (_, info) = taproot(&[(1, dep.cmr(a)), (1, dep.cmr(b))]);
        for cmr in [dep.cmr(a), dep.cmr(b)] {
            let cb = info.control_block(&(leaf_script(cmr), leaf_version())).unwrap();
            assert_eq!(cb.leaf_version, leaf_version());
            assert!(cb.verify_taproot_commitment(&secp, &info.output_key(), &leaf_script(cmr)));
        }
    }
    // leaf order does not matter for canonical TapBranch hashing
    let swapped = taproot(&[(1, dep.cmr(POOL_A_REMOVE)), (1, dep.cmr(POOL_A_SWAP))]).0;
    assert_eq!(swapped, s.pool_a);
}

#[test]
fn host_helpers() {
    assert_eq!(host_initial_lp(1_000_000, 4_000_000), 2_000_000);
    assert_eq!(host_initial_lp(1u64 << 32, 1u64 << 32), 0); // wrapping product
    assert_eq!(host_swap_out(1_000_000, 4_000_000, 10_000, N, D), 39_486);
    assert_eq!(host_swap_out(1_000_000, 4_000_000, 10_000, 0, D), host_swap_out(1_000_000, 4_000_000, 10_000, 1, 1));
    assert_eq!(host_add(1_000_000, 4_000_000, 100_000, 2_000_000), (400_000, 200_000));
    assert_eq!(host_remove(1_000_000, 4_000_000, 200_001, 2_000_000), (100_000, 400_002));
    assert_ne!(lp_asset_id(CREATION_TXID, 0), lp_asset_id(CREATION_TXID, 1));
}

#[test]
fn end_to_end_creation() {
    let dep = deployment();
    let s = scripts(&dep);
    let (d0, d1) = (1_000_000, 4_000_000);
    let m = host_initial_lp(d0, d1);
    let tx = Tx {
        inputs: vec![
            Input { txid: CREATION_TXID, vout: 0, issuance: Some(L), script: s.creation.clone(), ..Default::default() },
            inp(A0, d0, &user(), 1),
            inp(A1, d1, &user(), 2),
        ],
        outputs: [
            vec![out(A0, d0, &s.pool_a), out(A1, d1, &s.pool_b), out(dep.lp, L - m, &s.lp), out(dep.lp, m, &wallet_change())],
            fee_and_change().to_vec(),
        ].concat(),
        ..Default::default()
    };
    dep.spend(CREATION).witness("M", &m.to_string()).tx(tx.clone()).accepts();
    dep.spend(CREATION).witness("M", &(m + 1).to_string()).tx(tx).rejects();
}

const R0: u64 = 1_000_000;
const R1: u64 = 4_000_000;
const LRES: u64 = L - 2_000_000;

#[test]
fn end_to_end_swap_both_leaves_execute() {
    let dep = deployment();
    let s = scripts(&dep);
    let amount_in = 10_000;
    let payout = host_swap_out(R0, R1, amount_in, N, D);
    let tx = |payout: u64| Tx {
        inputs: vec![inp(A0, R0, &s.pool_a, 0), inp(A1, R1, &s.pool_b, 1), inp(A0, amount_in, &user(), 2)],
        outputs: [
            vec![out(A0, R0 + amount_in, &s.pool_a), out(A1, R1 - payout, &s.pool_b), out(A1, payout, &user())],
            fee_and_change().to_vec(),
        ].concat(),
        ..Default::default()
    };
    for (src, index) in [(POOL_A_SWAP, 0), (POOL_B_SWAP, 1)] {
        dep.spend(src).tx(Tx { index, ..tx(payout) }).accepts();
    }
    // one unit more than the host floor violates the pool A invariant
    dep.spend(POOL_A_SWAP).tx(tx(payout + 1)).rejects();
}

#[test]
fn end_to_end_add_three_predicates() {
    let dep = deployment();
    let s = scripts(&dep);
    let deposit0 = 100_000;
    let (deposit1, minted) = host_add(R0, R1, deposit0, L - LRES);
    let tx = Tx {
        inputs: vec![
            inp(A0, R0, &s.pool_a, 0), inp(A1, R1, &s.pool_b, 1), inp(dep.lp, LRES, &s.lp, 2),
            inp(A0, deposit0, &user(), 3), inp(A1, deposit1, &user(), 4),
        ],
        outputs: [
            vec![
                out(A0, R0 + deposit0, &s.pool_a), out(A1, R1 + deposit1, &s.pool_b),
                out(dep.lp, LRES - minted, &s.lp), out(dep.lp, minted, &user()),
            ],
            fee_and_change().to_vec(),
        ].concat(),
        ..Default::default()
    };
    for (src, index) in [(POOL_A_SWAP, 0), (POOL_B_SWAP, 1), (LP_ADD, 2)] {
        dep.spend(src).tx(Tx { index, ..tx.clone() }).accepts();
    }
}

#[test]
fn end_to_end_remove_three_predicates() {
    let dep = deployment();
    let s = scripts(&dep);
    let (b, user_lp) = (200_001, 250_000);
    let (p0, p1) = host_remove(R0, R1, b, L - LRES);
    let tx = Tx {
        inputs: vec![
            inp(A0, R0, &s.pool_a, 0), inp(A1, R1, &s.pool_b, 1), inp(dep.lp, LRES, &s.lp, 2),
            inp(dep.lp, user_lp, &user(), 3),
        ],
        outputs: [
            vec![
                out(A0, R0 - p0, &s.pool_a), out(A1, R1 - p1, &s.pool_b), out(dep.lp, LRES + b, &s.lp),
                out(A0, p0, &user()), out(A1, p1, &user()), out(dep.lp, user_lp - b, &user()),
            ],
            fee_and_change().to_vec(),
        ].concat(),
        ..Default::default()
    };
    for (src, index) in [(POOL_A_REMOVE, 0), (POOL_B_REMOVE, 1), (LP_REMOVE, 2)] {
        dep.spend(src).tx(Tx { index, ..tx.clone() }).accepts();
    }
}
