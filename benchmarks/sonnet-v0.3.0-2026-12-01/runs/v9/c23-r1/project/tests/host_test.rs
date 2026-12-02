//! Host construction: Taproot output scripts from Simplicity CMR leaves (leaf version 0xBE),
//! canonical TapBranch hashing, fixed internal key. Then executes predicates under those scripts.
mod common;
use common::{sha256, Input, Output, Spend, Tx};
use simplex::simplicityhl::elements::secp256k1_zkp::{Secp256k1, XOnlyPublicKey};
use simplex::simplicityhl::elements::taproot::{LeafVersion, TapLeafHash, TaprootBuilder};
use simplex::simplicityhl::elements::Script;
use simplex_contract::artifacts::contract::derived_contract::ContractArguments;
use simplex_contract::artifacts::contract::ContractProgram;
use simplex_contract::artifacts::pool_a_remove::derived_pool_a_remove::PoolARemoveArguments;
use simplex_contract::artifacts::pool_a_remove::PoolARemoveProgram;
use simplex_contract::artifacts::pool_a_swap::derived_pool_a_swap::PoolASwapArguments;
use simplex_contract::artifacts::pool_a_swap::PoolASwapProgram;
use simplex_contract::artifacts::pool_b_remove::derived_pool_b_remove::PoolBRemoveArguments;
use simplex_contract::artifacts::pool_b_remove::PoolBRemoveProgram;
use simplex_contract::artifacts::pool_b_swap::derived_pool_b_swap::PoolBSwapArguments;
use simplex_contract::artifacts::pool_b_swap::PoolBSwapProgram;
use simplex_contract::artifacts::lp_add::derived_lp_add::LpAddArguments;
use simplex_contract::artifacts::lp_add::LpAddProgram;
use simplex_contract::artifacts::lp_remove::derived_lp_remove::LpRemoveArguments;
use simplex_contract::artifacts::lp_remove::LpRemoveProgram;
use std::str::FromStr;

const INTERNAL: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
const A0: [u8; 32] = [0xa0; 32];
const A1: [u8; 32] = [0xb0; 32];
const LP: [u8; 32] = [0xc0; 32];

fn leaf(cmr: [u8; 32]) -> (Script, LeafVersion) {
    (Script::from(cmr.to_vec()), LeafVersion::from_u8(0xbe).unwrap())
}

/// 0x5120 || tweaked_x for one leaf (depth 0) or two leaves (depth 1 each, canonical branch order).
fn host_script(cmrs: &[[u8; 32]]) -> Vec<u8> {
    let secp = Secp256k1::verification_only();
    let internal = XOnlyPublicKey::from_str(INTERNAL).unwrap();
    let depth = if cmrs.len() == 1 { 0 } else { 1 };
    let mut builder = TaprootBuilder::new();
    for c in cmrs {
        let (s, v) = leaf(*c);
        builder = builder.add_leaf_with_ver(depth, s, v).unwrap();
    }
    let info = builder.finalize(&secp, internal).unwrap();
    let mut out = vec![0x51, 0x20];
    out.extend(info.output_key().into_inner().serialize());
    out
}

struct Hosts {
    create: Vec<u8>,
    pool_a: Vec<u8>,
    pool_b: Vec<u8>,
    pool_lp: Vec<u8>,
    cmrs: [[u8; 32]; 7],
    leaf_hashes: [[u8; 32]; 7],
}

fn hosts() -> Hosts {
    let fee = (997u64, 1000u64, 3u64);
    let c = ContractProgram::new(ContractArguments { asset0: A0, asset1: A1, out_a: 0, out_b: 1, out_lp: 2 });
    let sa = PoolASwapProgram::new(PoolASwapArguments {
        asset0: A0, asset1: A1, fee_num: fee.0, fee_den: fee.1, fee_diff: fee.2, in_b: 1, out_a: 0, out_b: 1,
    });
    let sb = PoolBSwapProgram::new(PoolBSwapArguments {
        asset0: A0, asset1: A1, fee_num: fee.0, fee_den: fee.1, fee_diff: fee.2, in_a: 0, out_a: 0, out_b: 1,
    });
    let ra = PoolARemoveProgram::new(PoolARemoveArguments {
        asset0: A0, asset1: A1, lp_asset: LP, in_b: 1, in_lp: 2, in_user_lp: 3, out_a: 0, out_b: 1, out_lp: 2,
    });
    let rb = PoolBRemoveProgram::new(PoolBRemoveArguments {
        asset0: A0, asset1: A1, lp_asset: LP, in_a: 0, in_lp: 2, in_user_lp: 3, out_a: 0, out_b: 1, out_lp: 2,
    });
    let la = LpAddProgram::new(LpAddArguments { lp_asset: LP, in_a: 0, in_b: 1, out_a: 0, out_b: 1, out_lp: 2 });
    let lr = LpRemoveProgram::new(LpRemoveArguments { lp_asset: LP, in_user_lp: 3, out_lp: 2 });
    let cmrs = [c.get_cmr(), sa.get_cmr(), ra.get_cmr(), sb.get_cmr(), rb.get_cmr(), la.get_cmr(), lr.get_cmr()];
    let leaf_hashes = [
        c.get_tapleaf_hash(), sa.get_tapleaf_hash(), ra.get_tapleaf_hash(), sb.get_tapleaf_hash(),
        rb.get_tapleaf_hash(), la.get_tapleaf_hash(), lr.get_tapleaf_hash(),
    ];
    Hosts {
        create: host_script(&[cmrs[0]]),
        pool_a: host_script(&[cmrs[1], cmrs[2]]),
        pool_b: host_script(&[cmrs[3], cmrs[4]]),
        pool_lp: host_script(&[cmrs[5], cmrs[6]]),
        cmrs,
        leaf_hashes,
    }
}

#[test]
fn leaf_hashes_use_version_be() {
    let h = hosts();
    for i in 0..7 {
        let (s, v) = leaf(h.cmrs[i]);
        assert_eq!(TapLeafHash::from_script(&s, v).to_byte_array(), h.leaf_hashes[i], "leaf {i}");
    }
}

#[test]
fn host_scripts_are_distinct_and_order_independent() {
    let h = hosts();
    let scripts = [&h.create, &h.pool_a, &h.pool_b, &h.pool_lp];
    for (i, a) in scripts.iter().enumerate() {
        assert_eq!(a.len(), 34);
        for b in scripts.iter().skip(i + 1) {
            assert_ne!(a, b);
        }
    }
    // canonical TapBranch: leaf insertion order does not matter
    assert_eq!(h.pool_a, host_script(&[h.cmrs[2], h.cmrs[1]]));
    println!("create  {}", hex::encode(&h.create));
    println!("pool A  {}", hex::encode(&h.pool_a));
    println!("pool B  {}", hex::encode(&h.pool_b));
    println!("pool LP {}", hex::encode(&h.pool_lp));
    println!("pool A script hash {}", hex::encode(sha256(&h.pool_a)));
}

fn swap_tx(h: &Hosts, n1: u64) -> Tx {
    Tx {
        inputs: vec![
            Input { asset: A0, amount: 1000, script: h.pool_a.clone(), txid: [1; 32], ..Default::default() },
            Input { asset: A1, amount: 1000, script: h.pool_b.clone(), txid: [2; 32], ..Default::default() },
            Input { asset: A0, amount: 5000, txid: [3; 32], ..Default::default() },
        ],
        outputs: vec![
            Output { asset: A0, amount: 1100, script: h.pool_a.clone() },
            Output { asset: A1, amount: n1, script: h.pool_b.clone() },
            Output { asset: A1, amount: 1000 - n1, script: vec![0x53] },
            Output { asset: [1; 32], amount: 1000, script: vec![] },
        ],
        ..Default::default()
    }
}

#[test]
fn swap_under_host_scripts() {
    let h = hosts();
    let spend = |tx: Tx, index: usize, src: &str| {
        Spend::new(src)
            .param("ASSET0", &format!("0x{}", hex::encode(A0)))
            .param("ASSET1", &format!("0x{}", hex::encode(A1)))
            .param("FEE_NUM", "997").param("FEE_DEN", "1000").param("FEE_DIFF", "3")
            .param("IN_A", "0").param("IN_B", "1").param("OUT_A", "0").param("OUT_B", "1")
            .tx(Tx { index, ..tx })
    };
    // Both leaves (A-swap at input0, B-swap at input1) accept the host-built swap of 100 A for 90 B.
    spend(swap_tx(&h, 910), 0, PoolASwapProgram::SOURCE).accepts();
    spend(swap_tx(&h, 910), 1, PoolBSwapProgram::SOURCE).accepts();
    spend(swap_tx(&h, 909), 0, PoolASwapProgram::SOURCE).rejects();
    // Successor must be the same host script: sending reserve A to the B pool script rejects.
    let mut t = swap_tx(&h, 910);
    t.outputs[0].script = h.pool_b.clone();
    spend(t, 0, PoolASwapProgram::SOURCE).rejects();
}
