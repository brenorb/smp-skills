//! Execution tests for the prediction-market covenant (simf/contract.simf).
//!
//! Coverage limits (see the report): reissuance-token commitments need the native
//! `hash_to_curve` jet with an argument, which the offline fixture cannot evaluate, so the
//! RT-dependent branches (1-4, 6, 7, 10, 11, 15-17) have no executed acceptance test here.
//! Burn outputs need a script whose hash equals the fixed burn literal, which has no known
//! preimage; burn-dependent tests therefore use a copy of the source in which only that literal
//! is replaced by the hash of `[0x6a]`.

mod common;

use common::{Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::simplicity::bitcoin::secp256k1::{Scalar, Secp256k1, XOnlyPublicKey};
use std::cell::Cell;

const SOURCE: &str = include_str!("../simf/contract.simf");
const BURN_LITERAL: &str = "0xcb87c4abf1ab1968f184f55a0ddbbb54a4da8123c05437a4fcc71c5bc2cab8c9";
const INTERNAL_KEY: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
const CA: [u8; 32] = [0xc0; 32];
const YES: [u8; 32] = [0xa1; 32];
const NO: [u8; 32] = [0xa2; 32];
const YR: [u8; 32] = [0xb1; 32];
const NR: [u8; 32] = [0xb2; 32];
const CPT: u64 = 10;
const EXPIRY: u32 = 1000;
const BURN_SCRIPT: [u8; 1] = [0x6a];
const RT_WITNESSES: [&str; 8] = [
    "IN_YR_ABF", "IN_YR_VBF", "IN_NR_ABF", "IN_NR_VBF", "OUT_YR_ABF", "OUT_YR_VBF", "OUT_NR_ABF", "OUT_NR_VBF",
];

fn lit(bytes: &[u8; 32]) -> String {
    format!("0x{}", hex::encode(bytes))
}

/// Branch path (L/R letters) to a SimplicityHL literal of nested Either values with unit leaves.
fn branch_literal(path: &str) -> String {
    path.chars().rev().fold("()".to_string(), |inner, c| {
        format!("{}({inner})", if c == 'L' { "Left" } else { "Right" })
    })
}

fn tagged(tag: &str, msg: &[u8]) -> [u8; 32] {
    let t = sha256(tag.as_bytes());
    sha256(&[t.as_slice(), t.as_slice(), msg].concat())
}

fn tapbranch(a: [u8; 32], b: [u8; 32]) -> [u8; 32] {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    tagged("TapBranch", &[lo.as_slice(), hi.as_slice()].concat())
}

/// S(s) = SHA256(0x5120 || x(Q)), Q = internal + tweak(branch(slot_leaf, leaf)).
fn tweaked_x(slot: u8, leaf: [u8; 32]) -> [u8; 32] {
    let slot_leaf = tagged("TapData", &[0x01, slot]);
    let branch = tapbranch(slot_leaf, leaf);
    let internal_bytes = hex::decode(INTERNAL_KEY).unwrap();
    let internal = XOnlyPublicKey::from_slice(&internal_bytes).unwrap();
    let tweak = tagged("TapTweak", &[internal_bytes.as_slice(), branch.as_slice()].concat());
    let scalar = Scalar::from_be_bytes(tweak).unwrap();
    let (q, _) = internal.add_tweak(&Secp256k1::new(), &scalar).unwrap();
    q.serialize()
}

fn with_params(spend: Spend<'_>) -> Spend<'_> {
    spend
        .param("ORACLE_KEY", "@PK1")
        .param("COLLATERAL_ASSET", &lit(&CA))
        .param("YES_ASSET", &lit(&YES))
        .param("NO_ASSET", &lit(&NO))
        .param("YES_RT", &lit(&YR))
        .param("NO_RT", &lit(&NR))
        .param("CPT", &CPT.to_string())
        .param("EXPIRY_HEIGHT", &EXPIRY.to_string())
}

/// Leaf hash of the executing program, read from the environment.
fn tapleaf_of(source: &str) -> [u8; 32] {
    let cell = Cell::new([0u8; 32]);
    let _ = with_params(Spend::new(source))
        .message(|env| {
            let bytes = env.jet("tapleaf_hash");
            let mut leaf = [0u8; 32];
            leaf.copy_from_slice(&bytes);
            cell.set(leaf);
            [0u8; 32]
        })
        .run();
    cell.get()
}

fn oracle_digest() -> [u8; 32] {
    let market = sha256(&[YES.as_slice(), NO.as_slice()].concat());
    sha256(&[market.as_slice(), &[0x01u8]].concat())
}

struct Ctx {
    source: String,
    leaf: [u8; 32],
}

impl Ctx {
    /// `burn = true` replaces only the burn literal with the hash of `[0x6a]`.
    fn new(burn: bool) -> Self {
        let source = if burn {
            SOURCE.replace(BURN_LITERAL, &lit_hash(&sha256(&BURN_SCRIPT)))
        } else {
            SOURCE.to_string()
        };
        let leaf = tapleaf_of(&source);
        Ctx { source, leaf }
    }

    fn script(&self, slot: u8) -> Vec<u8> {
        [&[0x51u8, 0x20][..], &tweaked_x(slot, self.leaf)[..]].concat()
    }

    /// A spend with every witness set to a neutral value; tests override what they vary.
    fn spend(&self, slot: u8, path: &str) -> Spend<'_> {
        let zero = lit(&[0u8; 32]);
        let mut s = with_params(Spend::new(&self.source))
            .witness("SLOT", &slot.to_string())
            .witness("BRANCH", &branch_literal(path))
            .witness("ORACLE_SIG", "@MSG1")
            .witness("ORACLE_OUTCOME", "true")
            .witness("TOKENS_BURNED", "5")
            .witness("BURN_TOKEN_ASSET", &lit(&YES))
            .witness("PAIRS_BURNED", "5")
            .message(|_| oracle_digest());
        for name in RT_WITNESSES {
            s = s.witness(name, &zero);
        }
        for c in 'A'..='X' {
            s = s.witness(&format!("PAD_{c}"), &zero);
        }
        s
    }
}

fn lit_hash(hash: &[u8; 32]) -> String {
    format!("0x{}", hex::encode(hash))
}

fn input(asset: [u8; 32], amount: u64, script: Vec<u8>) -> Input {
    Input { asset, amount, script, ..Default::default() }
}

fn output(asset: [u8; 32], amount: u64, script: Vec<u8>) -> Output {
    Output { asset, amount, script }
}

fn burn(asset: [u8; 32], amount: u64) -> Output {
    output(asset, amount, BURN_SCRIPT.to_vec())
}

fn fee() -> Output {
    Output::fee(1000)
}

fn tx(inputs: Vec<Input>, outputs: Vec<Output>, index: usize, locktime: u32) -> Tx {
    Tx { inputs, outputs, index, locktime, ..Default::default() }
}

// ---------------- branch 5: subsequent issuance collateral secondary (slot 4 / index 2) ----------------

fn b5_tx(c: &Ctx, out2_script: Vec<u8>) -> Tx {
    tx(
        vec![input(YES, 1, c.script(2)), Input::default(), input(CA, 500, c.script(4))],
        vec![Output::default(), fee(), output(YES, 7, out2_script)],
        2,
        0,
    )
}

#[test]
fn b5_accepts_output2_at_slot4_with_any_asset() {
    let c = Ctx::new(false);
    c.spend(4, "LRLL").tx(b5_tx(&c, c.script(4))).accepts();
}

#[test]
fn b5_rejects_output2_not_at_slot4() {
    let c = Ctx::new(false);
    c.spend(4, "LRLL").tx(b5_tx(&c, c.script(3))).rejects();
}

#[test]
fn b5_rejects_input0_not_at_slot2() {
    let c = Ctx::new(false);
    let mut t = b5_tx(&c, c.script(4));
    t.inputs[0].script = c.script(3);
    c.spend(4, "LRLL").tx(t).rejects();
}

// ---------------- branch 8: oracle resolution collateral secondary (slot 4 / index 2) ----------------

fn b8_tx(c: &Ctx) -> Tx {
    tx(
        vec![input(YES, 1, c.script(2)), Input::default(), input(CA, 500, c.script(4))],
        vec![Output::default(), fee()],
        2,
        0,
    )
}

#[test]
fn b8_accepts_and_ignores_unrelated_middle_output() {
    let c = Ctx::new(false);
    let mut t = b8_tx(&c);
    t.outputs = vec![Output::default(), output(YES, 3, vec![0x52]), fee()];
    c.spend(4, "LRRR").tx(t).accepts();
}

#[test]
fn b8_rejects_non_fee_last_output() {
    let c = Ctx::new(false);
    let mut t = b8_tx(&c);
    t.outputs = vec![Output::default(), output(CA, 1, vec![0x52])];
    c.spend(4, "LRRR").tx(t).rejects();
}

#[test]
fn b8_rejects_no_outputs_because_last_index_underflows() {
    let c = Ctx::new(false);
    let mut t = b8_tx(&c);
    t.outputs = vec![];
    c.spend(4, "LRRR").tx(t).rejects();
}

#[test]
fn b8_rejects_input2_with_issuance() {
    let c = Ctx::new(false);
    let mut t = b8_tx(&c);
    t.inputs[2].issuance = Some(1);
    c.spend(4, "LRRR").tx(t).rejects();
}

#[test]
fn b8_rejects_input2_wrong_collateral_asset() {
    let c = Ctx::new(false);
    let mut t = b8_tx(&c);
    t.inputs[2].asset = YES;
    c.spend(4, "LRRR").tx(t).rejects();
}

#[test]
fn b8_rejects_branch_path_of_another_branch() {
    let c = Ctx::new(false);
    c.spend(4, "LRRL").tx(b8_tx(&c)).rejects();
}

#[test]
fn b8_rejects_wrong_current_index() {
    let c = Ctx::new(false);
    let mut t = b8_tx(&c);
    t.index = 1;
    t.inputs[1].script = c.script(4);
    c.spend(4, "LRRR").tx(t).rejects();
}

// ---------------- branch 12: expiry collateral secondary (slot 4 / index 2) ----------------

fn b12_tx(c: &Ctx, locktime: u32) -> Tx {
    tx(
        vec![input(YES, 1, c.script(2)), Input::default(), input(CA, 500, c.script(4))],
        vec![Output::default(), fee()],
        2,
        locktime,
    )
}

#[test]
fn b12_accepts_at_expiry_height() {
    let c = Ctx::new(false);
    c.spend(4, "RLRR").tx(b12_tx(&c, EXPIRY)).accepts();
}

#[test]
fn b12_rejects_below_expiry_height() {
    let c = Ctx::new(false);
    c.spend(4, "RLRR").tx(b12_tx(&c, EXPIRY - 1)).rejects();
}

#[test]
fn b12_rejects_final_sequences_which_disable_locktime() {
    let c = Ctx::new(false);
    let mut t = b12_tx(&c, EXPIRY);
    for i in t.inputs.iter_mut() {
        i.sequence = 0xffff_ffff;
    }
    c.spend(4, "RLRR").tx(t).rejects();
}

// ---------------- branch 9: resolved redemption (slot 5 = YES, 6 = NO / index 0) ----------------

#[test]
fn b9_yes_zero_remaining_burns_winning_tokens() {
    let c = Ctx::new(true);
    // B(5) = 5 * (2 * 10) = 100
    let t = tx(vec![input(CA, 100, c.script(5))], vec![burn(YES, 5), fee()], 0, 0);
    c.spend(5, "RLLL").tx(t).accepts();
}

#[test]
fn b9_yes_positive_remaining_returns_collateral() {
    let c = Ctx::new(true);
    let t = tx(
        vec![input(CA, 150, c.script(5))],
        vec![output(CA, 50, c.script(5)), burn(YES, 5), fee()],
        0,
        0,
    );
    c.spend(5, "RLLL").tx(t).accepts();
}

#[test]
fn b9_no_slot6_pays_no_asset() {
    let c = Ctx::new(true);
    let t = tx(vec![input(CA, 100, c.script(6))], vec![burn(NO, 5), fee()], 0, 0);
    c.spend(6, "RLLL").tx(t).accepts();
}

#[test]
fn b9_rejects_wrong_winner_asset_for_slot() {
    let c = Ctx::new(true);
    let t = tx(vec![input(CA, 100, c.script(6))], vec![burn(YES, 5), fee()], 0, 0);
    c.spend(6, "RLLL").tx(t).rejects();
}

#[test]
fn b9_rejects_burn_output_not_at_burn_script() {
    let c = Ctx::new(true);
    let t = tx(vec![input(CA, 100, c.script(5))], vec![output(YES, 5, vec![0x52]), fee()], 0, 0);
    c.spend(5, "RLLL").tx(t).rejects();
}

#[test]
fn b9_rejects_short_collateral_remainder() {
    let c = Ctx::new(true);
    let t = tx(
        vec![input(CA, 150, c.script(5))],
        vec![output(CA, 49, c.script(5)), burn(YES, 5), fee()],
        0,
        0,
    );
    c.spend(5, "RLLL").tx(t).rejects();
}

// ---------------- branch 13: expired redemption (slot 7 / index 0) ----------------

#[test]
fn b13_zero_remaining_burns_chosen_outcome() {
    let c = Ctx::new(true);
    // safe_multiply(5, 10) = 50
    let t = tx(vec![input(CA, 50, c.script(7))], vec![burn(YES, 5), fee()], 0, EXPIRY);
    c.spend(7, "RRLL").tx(t).accepts();
}

#[test]
fn b13_positive_remaining_keeps_collateral_at_slot7() {
    let c = Ctx::new(true);
    let t = tx(
        vec![input(CA, 80, c.script(7))],
        vec![output(CA, 30, c.script(7)), burn(YES, 5), fee()],
        0,
        EXPIRY,
    );
    c.spend(7, "RRLL").tx(t).accepts();
}

#[test]
fn b13_no_outcome_burn() {
    let c = Ctx::new(true);
    let t = tx(vec![input(CA, 50, c.script(7))], vec![burn(NO, 5), fee()], 0, EXPIRY);
    c.spend(7, "RRLL").witness("BURN_TOKEN_ASSET", &lit(&NO)).tx(t).accepts();
}

#[test]
fn b13_rejects_burn_asset_other_than_yes_or_no() {
    let c = Ctx::new(true);
    let t = tx(vec![input(CA, 50, c.script(7))], vec![burn(CA, 5), fee()], 0, EXPIRY);
    c.spend(7, "RRLL").witness("BURN_TOKEN_ASSET", &lit(&[7u8; 32])).tx(t).rejects();
}

#[test]
fn b13_rejects_before_expiry_height() {
    let c = Ctx::new(true);
    let t = tx(vec![input(CA, 50, c.script(7))], vec![burn(YES, 5), fee()], 0, EXPIRY - 1);
    c.spend(7, "RRLL").tx(t).rejects();
}

// ---------------- branch 14: partial cancellation (slot 4 / index 0) ----------------

#[test]
fn b14_partial_cancellation_accepts() {
    let c = Ctx::new(true);
    // B(5) = 100; remaining = 150 - 100 = 50
    let t = tx(
        vec![input(CA, 150, c.script(4))],
        vec![output(CA, 50, c.script(4)), burn(YES, 5), burn(NO, 5), fee()],
        0,
        0,
    );
    c.spend(4, "RRLR").tx(t).accepts();
}

#[test]
fn b14_rejects_zero_remaining() {
    let c = Ctx::new(true);
    let t = tx(
        vec![input(CA, 100, c.script(4))],
        vec![output(CA, 0, c.script(4)), burn(YES, 5), burn(NO, 5), fee()],
        0,
        0,
    );
    c.spend(4, "RRLR").tx(t).rejects();
}

// ---------------- entry and witness plumbing ----------------

#[test]
fn entry_rejects_slot_that_does_not_match_current_script() {
    let c = Ctx::new(false);
    c.spend(3, "LRLL").tx(b5_tx(&c, c.script(4))).rejects();
}

#[test]
fn padding_pairs_must_be_equal() {
    let c = Ctx::new(false);
    c.spend(4, "LRRR").witness("PAD_B", &lit(&[1u8; 32])).tx(b8_tx(&c)).rejects();
}

#[test]
fn padding_control_accepts_when_pairs_match() {
    let c = Ctx::new(false);
    c.spend(4, "LRRR").witness("PAD_B", &lit(&[0u8; 32])).tx(b8_tx(&c)).accepts();
}
