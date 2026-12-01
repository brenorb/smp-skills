//! Acceptance/rejection execution tests for the lending spending predicate.
//!
//! Parameters used throughout (fixed for every test):
//!   CA = 0x11.., C = 22000, PA = 0x22.., P = 10000, R = 1000, E = 1000, BN = 0x33.., LN = 0x44..
//! Derived values: I = 1000, T = 11000, Q(x) = x/10, U(x) = 2x (since C/T = 2).
//! Each vault/principal/NFT script is a placeholder whose SHA256 is the deployed hash.
mod common;
use common::{Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::simplicity::bitcoin::secp256k1::{Scalar, Secp256k1, XOnlyPublicKey};
use std::cell::RefCell;

const SOURCE: &str = include_str!("../simf/contract.simf");
const INTERNAL: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

const CA: [u8; 32] = [0x11; 32];
const PA: [u8; 32] = [0x22; 32];
const BN: [u8; 32] = [0x33; 32];
const LN: [u8; 32] = [0x44; 32];

const PH_SPK: [u8; 2] = [0x52, 0x01];
const LA_SPK: [u8; 2] = [0x53, 0x01];
const LF_SPK: [u8; 2] = [0x54, 0x01];
const FA_SPK: [u8; 2] = [0x55, 0x01];
const FF_SPK: [u8; 2] = [0x56, 0x01];
const OTHER_SPK: [u8; 1] = [0x57];
const BURN_SPK: [u8; 3] = [0x6a, 0x01, 0x00];

const ACCEPT: &str = "Left(Left(()))";
const CANCEL: &str = "Left(Right(()))";

fn partial(d: u64, x: u64) -> String {
    format!("Right(Left(Left(({d}, {x}))))")
}
fn full(d: u64) -> String {
    format!("Right(Left(Right({d})))")
}
fn liquidate(d: u64) -> String {
    format!("Right(Right({d}))")
}

// ---- parameters and independent tap/state computation -----------------------

fn hx(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(bytes))
}

fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
        .param("CA", &hx(&CA))
        .param("C", "22000")
        .param("PA", &hx(&PA))
        .param("P", "10000")
        .param("R", "1000")
        .param("E", "1000")
        .param("BN", &hx(&BN))
        .param("LN", &hx(&LN))
        .param("PH", &hx(&sha256(&PH_SPK)))
        .param("LA", &hx(&sha256(&LA_SPK)))
        .param("LF", &hx(&sha256(&LF_SPK)))
        .param("FA", &hx(&sha256(&FA_SPK)))
        .param("FF", &hx(&sha256(&FF_SPK)))
}

fn with(selector: &str, tx: Tx) -> Spend<'static> {
    spend().witness("SELECTOR", selector).tx(tx)
}

/// Tagged hash H(H(tag) || H(tag) || data).
fn tagged(tag: &str, data: &[u8]) -> [u8; 32] {
    let t = sha256(tag.as_bytes());
    sha256(&[t.as_slice(), t.as_slice(), data].concat())
}

fn tap_branch(a: [u8; 32], b: [u8; 32]) -> [u8; 32] {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    tagged("TapBranch/elements", &[&lo[..], &hi[..]].concat())
}

fn tap_data(value: [u8; 32]) -> [u8; 32] {
    tagged("TapData", &value)
}

fn flag_word(flag: bool) -> [u8; 32] {
    let mut word = [0u8; 32];
    word[31] = flag as u8;
    word
}

fn u64_word(v: u64) -> [u8; 32] {
    let mut word = [0u8; 32];
    word[24..].copy_from_slice(&v.to_be_bytes());
    word
}

/// Executing leaf hash, read from the native `tapleaf_hash` jet during a probe run.
/// The probe fails at satisfaction (no witness), which is expected.
fn tapleaf() -> [u8; 32] {
    let seen: RefCell<Option<Vec<u8>>> = RefCell::new(None);
    let _ = spend()
        .message(|env| {
            *seen.borrow_mut() = Some(env.jet("tapleaf_hash"));
            [0u8; 32]
        })
        .run();
    seen.into_inner().expect("probe ran").try_into().expect("32 bytes")
}

/// scriptPubKey 5120 || tweaked_x for state (a, d), with the executing leaf as the current leaf.
fn state_spk(flag: bool, d: u64) -> Vec<u8> {
    let leaf = tapleaf();
    let branch = tap_branch(leaf, tap_data(flag_word(flag)));
    let root = tap_branch(branch, tap_data(u64_word(d)));
    let internal = XOnlyPublicKey::from_slice(&hex::decode(INTERNAL).unwrap()).unwrap();
    let tweak_bytes = tagged("TapTweak/elements", &[&internal.serialize()[..], &root[..]].concat());
    let tweak = Scalar::from_be_bytes(tweak_bytes).unwrap();
    let (tweaked, _) = internal.add_tweak(&Secp256k1::new(), &tweak).unwrap();
    let mut spk = vec![0x51, 0x20];
    spk.extend_from_slice(&tweaked.serialize());
    spk
}

fn input(asset: [u8; 32], amount: u64, script: Vec<u8>) -> Input {
    Input { asset, amount, script, ..Default::default() }
}

fn output(asset: [u8; 32], amount: u64, script: Vec<u8>) -> Output {
    Output { asset, amount, script }
}

fn burn(asset: [u8; 32], amount: u64) -> Output {
    output(asset, amount, BURN_SPK.to_vec())
}

fn tx(inputs: Vec<Input>, outputs: Vec<Output>, index: usize) -> Tx {
    Tx { inputs, outputs, index, ..Default::default() }
}

// ---- acceptance -------------------------------------------------------------

fn acceptance_tx() -> Tx {
    tx(
        vec![input(CA, 22000, state_spk(false, 11000)), input(LN, 1, vec![0x51])],
        vec![
            output(CA, 22000, state_spk(true, 11000)),
            output(PA, 10000, PH_SPK.to_vec()),
            output(LN, 1, OTHER_SPK.to_vec()),
        ],
        0,
    )
}

#[test]
fn acceptance_accepts() {
    with(ACCEPT, acceptance_tx()).accepts();
}

#[test]
fn acceptance_rejects_collateral_output_not_active_state() {
    let mut t = acceptance_tx();
    t.outputs[0].script = state_spk(false, 11000);
    with(ACCEPT, t).rejects();
}

#[test]
fn acceptance_rejects_collateral_input_wrong_state() {
    let mut t = acceptance_tx();
    t.inputs[0].script = state_spk(true, 11000);
    with(ACCEPT, t).rejects();
}

#[test]
fn acceptance_rejects_wrong_principal_amount() {
    let mut t = acceptance_tx();
    t.outputs[1].amount = 10001;
    with(ACCEPT, t).rejects();
}

#[test]
fn acceptance_rejects_principal_to_wrong_script() {
    let mut t = acceptance_tx();
    t.outputs[1].script = OTHER_SPK.to_vec();
    with(ACCEPT, t).rejects();
}

#[test]
fn acceptance_rejects_lender_nft_amount_not_one() {
    let mut t = acceptance_tx();
    t.outputs[2].amount = 2;
    with(ACCEPT, t).rejects();
}

#[test]
fn acceptance_rejects_wrong_current_index() {
    let mut t = acceptance_tx();
    t.index = 1;
    with(ACCEPT, t).rejects();
}

// ---- cancellation -----------------------------------------------------------

fn cancel_tx() -> Tx {
    tx(
        vec![
            input(CA, 22000, state_spk(false, 11000)),
            input(LN, 1, vec![0x51]),
            input(BN, 1, vec![0x51]),
        ],
        vec![burn(LN, 1), burn(BN, 1)],
        0,
    )
}

#[test]
fn cancellation_accepts() {
    with(CANCEL, cancel_tx()).accepts();
}

#[test]
fn cancellation_rejects_lender_nft_not_burned() {
    let mut t = cancel_tx();
    t.outputs[0] = output(LN, 1, OTHER_SPK.to_vec());
    with(CANCEL, t).rejects();
}

#[test]
fn cancellation_rejects_borrower_nft_not_burned() {
    let mut t = cancel_tx();
    t.outputs[1] = output(BN, 1, OTHER_SPK.to_vec());
    with(CANCEL, t).rejects();
}

// ---- partial repayment ------------------------------------------------------

/// Debt T = 11000 (no interest paid yet): paid = 0, so vault inputs are not inspected.
fn partial_full_debt_tx() -> Tx {
    tx(
        vec![
            input(BN, 1, vec![0x51]),
            input(CA, 22000, state_spk(true, 11000)),
            input(PA, 5000, vec![0x58]),
            input(PA, 100, vec![0x59]),
        ],
        vec![
            output(BN, 1, vec![0x51]),
            output(CA, 16000, state_spk(true, 8000)),
            output(PA, 2900, LA_SPK.to_vec()),
            output(PA, 100, FF_SPK.to_vec()),
        ],
        1,
    )
}

#[test]
fn partial_with_no_interest_paid_accepts() {
    with(&partial(11000, 3000), partial_full_debt_tx()).accepts();
}

#[test]
fn partial_rejects_zero_repayment() {
    with(&partial(11000, 0), partial_full_debt_tx()).rejects();
}

#[test]
fn partial_rejects_repayment_equal_to_debt() {
    with(&partial(11000, 11000), partial_full_debt_tx()).rejects();
}

#[test]
fn partial_rejects_collateral_release_off_by_one() {
    let mut t = partial_full_debt_tx();
    t.outputs[1].amount = 16001;
    with(&partial(11000, 3000), t).rejects();
}

#[test]
fn partial_rejects_collateral_input_short() {
    let mut t = partial_full_debt_tx();
    t.inputs[1].amount = 21999;
    with(&partial(11000, 3000), t).rejects();
}

#[test]
fn partial_rejects_lender_successor_amount_wrong() {
    let mut t = partial_full_debt_tx();
    t.outputs[2].amount = 2901;
    with(&partial(11000, 3000), t).rejects();
}

#[test]
fn partial_rejects_protocol_output_to_active_script_when_finalized() {
    // Protocol total equals Q(I) here, so the successor must be the finalized vault FF.
    let mut t = partial_full_debt_tx();
    t.outputs[3].script = FA_SPK.to_vec();
    with(&partial(11000, 3000), t).rejects();
}

/// Debt 10500: paid = 500 so the protocol vault is consumed (protocol_paid 50 < Q(I) = 100).
fn partial_protocol_tx() -> Tx {
    tx(
        vec![
            input(BN, 1, vec![0x51]),
            input(CA, 21000, state_spk(true, 10500)),
            input(PA, 5000, LA_SPK.to_vec()),
            input(PA, 500, FA_SPK.to_vec()),
        ],
        vec![
            output(BN, 1, vec![0x51]),
            output(CA, 19000, state_spk(true, 9500)),
            output(PA, 5950, LA_SPK.to_vec()),
            output(PA, 550, FF_SPK.to_vec()),
        ],
        1,
    )
}

#[test]
fn partial_with_protocol_vault_accepts() {
    with(&partial(10500, 1000), partial_protocol_tx()).accepts();
}

#[test]
fn partial_rejects_protocol_input_not_active_vault() {
    let mut t = partial_protocol_tx();
    t.inputs[3].script = FF_SPK.to_vec();
    with(&partial(10500, 1000), t).rejects();
}

#[test]
fn partial_rejects_protocol_successor_wrong_amount() {
    let mut t = partial_protocol_tx();
    t.outputs[3].amount = 551;
    with(&partial(10500, 1000), t).rejects();
}

/// Debt 8000 after 3000 paid: protocol_paid = 100 = Q(I), so no protocol vault checks occur.
fn partial_after_protocol_tx() -> Tx {
    tx(
        vec![
            input(BN, 1, vec![0x51]),
            input(CA, 16000, state_spk(true, 8000)),
            input(PA, 5000, LA_SPK.to_vec()),
        ],
        vec![
            output(BN, 1, vec![0x51]),
            output(CA, 12000, state_spk(true, 6000)),
            output(PA, 7000, LA_SPK.to_vec()),
        ],
        1,
    )
}

#[test]
fn partial_after_finalized_protocol_fee_accepts() {
    with(&partial(8000, 2000), partial_after_protocol_tx()).accepts();
}

#[test]
fn partial_rejects_lender_input_wrong_script() {
    let mut t = partial_after_protocol_tx();
    t.inputs[2].script = LF_SPK.to_vec();
    with(&partial(8000, 2000), t).rejects();
}

// ---- full repayment ---------------------------------------------------------

fn full_tx() -> Tx {
    tx(
        vec![
            input(BN, 1, vec![0x51]),
            input(CA, 16000, state_spk(true, 8000)),
            input(PA, 5000, LA_SPK.to_vec()),
        ],
        vec![burn(BN, 1), output(PA, 13000, LF_SPK.to_vec())],
        1,
    )
}

#[test]
fn full_repayment_accepts() {
    with(&full(8000), full_tx()).accepts();
}

#[test]
fn full_repayment_rejects_lender_successor_not_finalized() {
    let mut t = full_tx();
    t.outputs[1].script = LA_SPK.to_vec();
    with(&full(8000), t).rejects();
}

#[test]
fn full_repayment_rejects_borrower_nft_not_burned() {
    let mut t = full_tx();
    t.outputs[0] = output(BN, 1, vec![0x51]);
    with(&full(8000), t).rejects();
}

#[test]
fn full_repayment_rejects_wrong_debt_state() {
    with(&full(7999), full_tx()).rejects();
}

// ---- liquidation ------------------------------------------------------------

fn liquidation_tx(locktime: u32) -> Tx {
    Tx {
        locktime,
        ..tx(
            vec![input(CA, 16000, state_spk(true, 8000)), input(LN, 1, vec![0x51])],
            vec![burn(LN, 1)],
            0,
        )
    }
}

#[test]
fn liquidation_at_expiry_height_accepts() {
    with(&liquidate(8000), liquidation_tx(1000)).accepts();
}

#[test]
fn liquidation_after_expiry_height_accepts() {
    with(&liquidate(8000), liquidation_tx(1001)).accepts();
}

#[test]
fn liquidation_before_expiry_height_rejects() {
    with(&liquidate(8000), liquidation_tx(999)).rejects();
}

#[test]
fn liquidation_rejects_collateral_wrong_debt_state() {
    with(&liquidate(7999), liquidation_tx(1000)).rejects();
}

#[test]
fn liquidation_rejects_lender_nft_not_burned() {
    let mut t = liquidation_tx(1000);
    t.outputs[0] = output(LN, 1, OTHER_SPK.to_vec());
    with(&liquidate(8000), t).rejects();
}
