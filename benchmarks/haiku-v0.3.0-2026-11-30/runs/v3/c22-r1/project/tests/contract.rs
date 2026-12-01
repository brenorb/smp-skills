mod common;
use common::{Env, Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::simplicity::bitcoin::secp256k1::{Scalar as SecpScalar, Secp256k1, XOnlyPublicKey};
use std::cell::RefCell;

const SOURCE: &str = include_str!("../simf/contract.simf");
const ZERO: &str = "0x0000000000000000000000000000000000000000000000000000000000000000";
const INTERNAL_KEY: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
const CA: [u8; 32] = [0xc1; 32];
const BURN_SCRIPT_HASH: &str = "cb87c4abf1ab1968f184f55a0ddbbb54a4da8123c05437a4fcc71c5bc2cab8c9";

thread_local! {
    static LEAF: RefCell<Vec<u8>> = RefCell::new(Vec::new());
}

fn hex32(byte: u8) -> String {
    format!("0x{}", hex::encode([byte; 32]))
}

fn tagged(tag: &str, parts: &[&[u8]]) -> [u8; 32] {
    let t = sha256(tag.as_bytes());
    let mut msg = Vec::new();
    msg.extend_from_slice(&t);
    msg.extend_from_slice(&t);
    for p in parts {
        msg.extend_from_slice(p);
    }
    sha256(&msg)
}

/// Current executing tapleaf hash, read from the native environment of a throwaway run.
fn tapleaf() -> Vec<u8> {
    let _ = base()
        .message(|env: &Env| {
            LEAF.with(|l| *l.borrow_mut() = env.jet("tapleaf_hash"));
            [0u8; 32]
        })
        .run();
    LEAF.with(|l| l.borrow().clone())
}

/// x-only key of S(slot) tweak: TapBranch(canonical) then TapTweak(internal, branch).
fn tweaked_x(slot: u8) -> [u8; 32] {
    let leaf: [u8; 32] = tapleaf().try_into().unwrap();
    let slot_leaf = tagged("TapData", &[&[0x01, slot]]);
    let (a, b) = if slot_leaf <= leaf { (slot_leaf, leaf) } else { (leaf, slot_leaf) };
    let branch = tagged("TapBranch", &[&a, &b]);
    let tweak = tagged("TapTweak", &[&hex::decode(INTERNAL_KEY).unwrap(), &branch]);
    let secp = Secp256k1::new();
    let internal = XOnlyPublicKey::from_slice(&hex::decode(INTERNAL_KEY).unwrap()).unwrap();
    let scalar = SecpScalar::from_be_bytes(tweak).unwrap();
    let (tweaked, _) = internal.add_tweak(&secp, &scalar).unwrap();
    tweaked.serialize()
}

/// scriptPubKey bytes 0x5120 || x whose SHA256 is S(slot).
fn script_bytes(slot: u8) -> Vec<u8> {
    [vec![0x51, 0x20], tweaked_x(slot).to_vec()].concat()
}

fn slot_in(slot: u8) -> Input {
    Input { script: script_bytes(slot), ..Default::default() }
}
fn ca_in(amount: u64, slot: u8) -> Input {
    Input { asset: CA, amount, script: script_bytes(slot), ..Default::default() }
}
fn ca_out(amount: u64, slot: u8) -> Output {
    Output { asset: CA, amount, script: script_bytes(slot) }
}

/// Every parameter and witness set to a valid default; tests override only what they need.
fn base<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
        .param("ORACLE_KEY", "@PK1")
        .param("COLLATERAL_ASSET", &hex32(0xc1))
        .param("YES_ASSET", &hex32(0xa1))
        .param("NO_ASSET", &hex32(0xb1))
        .param("YES_RT", &hex32(0xd1))
        .param("NO_RT", &hex32(0xe1))
        .param("CPT", "10")
        .param("EXPIRY_HEIGHT", "500")
        .witness("SLOT", "0")
        .witness("BRANCH", "Left(Left(Left(Left(()))))")
        .witness("Y_IN_ABF", ZERO)
        .witness("Y_IN_VBF", ZERO)
        .witness("N_IN_ABF", ZERO)
        .witness("N_IN_VBF", ZERO)
        .witness("Y_OUT_ABF", ZERO)
        .witness("Y_OUT_VBF", ZERO)
        .witness("N_OUT_ABF", ZERO)
        .witness("N_OUT_VBF", ZERO)
        .witness("ORACLE_SIG", "@INVALID")
        .witness("OUTCOME", "0")
        .witness("TOKENS_BURNED", "0")
        .witness("BURN_TOKEN_ASSET", ZERO)
        .witness("PAIRS_BURNED", "0")
        .witness("PAD_A", ZERO)
        .witness("PAD_B", ZERO)
        .witness("PAD_C", ZERO)
        .witness("PAD_D", ZERO)
        .witness("PAD_E", ZERO)
        .witness("PAD_F", ZERO)
        .witness("PAD_G", ZERO)
        .witness("PAD_H", ZERO)
        .witness("PAD_I", ZERO)
        .witness("PAD_J", ZERO)
        .witness("PAD_K", ZERO)
        .witness("PAD_L", ZERO)
        .witness("PAD_M", ZERO)
        .witness("PAD_N", ZERO)
        .witness("PAD_O", ZERO)
        .witness("PAD_P", ZERO)
        .witness("PAD_Q", ZERO)
        .witness("PAD_R", ZERO)
        .witness("PAD_S", ZERO)
        .witness("PAD_T", ZERO)
        .witness("PAD_U", ZERO)
        .witness("PAD_V", ZERO)
        .witness("PAD_W", ZERO)
        .witness("PAD_X", ZERO)
}

// Branch paths as Tree witness literals.
const B5: &str = "Left(Right(Left(Left(()))))"; // LRLL
const B8: &str = "Left(Right(Right(Right(()))))"; // LRRR
const B12: &str = "Right(Left(Right(Right(()))))"; // RLRR

/// Branch 8 transaction: slot 4 at index 2, input 0 at S(2), input 2 explicit CA, last output fee.
fn tx_b8() -> Tx {
    Tx {
        inputs: vec![slot_in(2), Input::default(), ca_in(1000, 4)],
        outputs: vec![Output::default(), Output::fee(1000)],
        index: 2,
        ..Default::default()
    }
}

#[test]
fn branch_05_accepts() {
    let tx = Tx {
        inputs: vec![slot_in(2), Input::default(), ca_in(1000, 4)],
        outputs: vec![Output::default(), Output::fee(1000), ca_out(500, 4)],
        index: 2,
        ..Default::default()
    };
    base().witness("SLOT", "4").witness("BRANCH", B5).tx(tx).accepts();
}

#[test]
fn branch_05_rejects_wrong_slot_witness() {
    let tx = Tx {
        inputs: vec![slot_in(2), Input::default(), ca_in(1000, 4)],
        outputs: vec![Output::default(), Output::fee(1000), ca_out(500, 4)],
        index: 2,
        ..Default::default()
    };
    base().witness("SLOT", "3").witness("BRANCH", B5).tx(tx).rejects();
}

#[test]
fn branch_05_rejects_padding_mismatch() {
    let tx = Tx {
        inputs: vec![slot_in(2), Input::default(), ca_in(1000, 4)],
        outputs: vec![Output::default(), Output::fee(1000), ca_out(500, 4)],
        index: 2,
        ..Default::default()
    };
    base().witness("SLOT", "4").witness("BRANCH", B5).witness("PAD_B", &hex32(0x01)).tx(tx).rejects();
}

#[test]
fn branch_05_rejects_issuance_on_collateral_input() {
    let mut input = ca_in(1000, 4);
    input.issuance = Some(5);
    let tx = Tx {
        inputs: vec![slot_in(2), Input::default(), input],
        outputs: vec![Output::default(), Output::fee(1000), ca_out(500, 4)],
        index: 2,
        ..Default::default()
    };
    base().witness("SLOT", "4").witness("BRANCH", B5).tx(tx).rejects();
}

#[test]
fn branch_05_rejects_wrong_index() {
    let tx = Tx {
        inputs: vec![slot_in(2), ca_in(1000, 4), ca_in(1000, 4)],
        outputs: vec![Output::default(), Output::fee(1000), ca_out(500, 4)],
        index: 1,
        ..Default::default()
    };
    base().witness("SLOT", "4").witness("BRANCH", B5).tx(tx).rejects();
}

#[test]
fn branch_05_rejects_output2_wrong_script() {
    let tx = Tx {
        inputs: vec![slot_in(2), Input::default(), ca_in(1000, 4)],
        outputs: vec![Output::default(), Output::fee(1000), ca_out(500, 3)],
        index: 2,
        ..Default::default()
    };
    base().witness("SLOT", "4").witness("BRANCH", B5).tx(tx).rejects();
}

#[test]
fn branch_08_accepts() {
    base().witness("SLOT", "4").witness("BRANCH", B8).tx(tx_b8()).accepts();
}

#[test]
fn branch_08_accepts_unrestricted_collateral_amount() {
    let tx = Tx { inputs: vec![slot_in(2), Input::default(), ca_in(1, 4)], ..tx_b8() };
    base().witness("SLOT", "4").witness("BRANCH", B8).tx(tx).accepts();
}

#[test]
fn branch_08_rejects_missing_fee_output() {
    let tx = Tx { outputs: vec![Output::default()], ..tx_b8() };
    base().witness("SLOT", "4").witness("BRANCH", B8).tx(tx).rejects();
}

#[test]
fn branch_08_rejects_non_fee_last_output() {
    let tx = Tx { outputs: vec![Output::fee(1000), Output::default()], ..tx_b8() };
    base().witness("SLOT", "4").witness("BRANCH", B8).tx(tx).rejects();
}

#[test]
fn branch_08_rejects_non_collateral_input2() {
    let mut input = ca_in(1000, 4);
    input.asset = [0xa1; 32];
    let tx = Tx { inputs: vec![slot_in(2), Input::default(), input], ..tx_b8() };
    base().witness("SLOT", "4").witness("BRANCH", B8).tx(tx).rejects();
}

#[test]
fn branch_08_rejects_issuance_on_input2() {
    let mut input = ca_in(1000, 4);
    input.issuance = Some(7);
    let tx = Tx { inputs: vec![slot_in(2), Input::default(), input], ..tx_b8() };
    base().witness("SLOT", "4").witness("BRANCH", B8).tx(tx).rejects();
}

#[test]
fn branch_08_rejects_input0_wrong_script() {
    let tx = Tx { inputs: vec![slot_in(3), Input::default(), ca_in(1000, 4)], ..tx_b8() };
    base().witness("SLOT", "4").witness("BRANCH", B8).tx(tx).rejects();
}

#[test]
fn branch_12_accepts_at_expiry_height() {
    let tx = Tx { locktime: 500, ..tx_b8() };
    base().witness("SLOT", "4").witness("BRANCH", B12).tx(tx).accepts();
}

#[test]
fn branch_12_accepts_above_expiry_height() {
    let tx = Tx { locktime: 501, ..tx_b8() };
    base().witness("SLOT", "4").witness("BRANCH", B12).tx(tx).accepts();
}

#[test]
fn branch_12_rejects_below_expiry_height() {
    let tx = Tx { locktime: 499, ..tx_b8() };
    base().witness("SLOT", "4").witness("BRANCH", B12).tx(tx).rejects();
}

#[test]
fn branch_08_ignores_locktime() {
    // Branch 8 has no height check, so a below-expiry locktime does not affect it.
    let tx = Tx { locktime: 499, ..tx_b8() };
    base().witness("SLOT", "4").witness("BRANCH", B8).tx(tx).accepts();
}

#[test]
fn burn_script_hash_preimage_probe() {
    // Informational: is the burn hash the SHA256 of a simple script? (not asserted)
    let candidates: Vec<Vec<u8>> = vec![vec![0x6a], vec![0x6a, 0x00], vec![]];
    for c in candidates {
        println!("sha256({}) = {}", hex::encode(&c), hex::encode(sha256(&c)));
    }
    println!("burn constant = {BURN_SCRIPT_HASH}");
}
