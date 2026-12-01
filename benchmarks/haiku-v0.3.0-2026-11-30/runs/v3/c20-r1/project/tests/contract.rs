mod common;

use common::{Input, Output, Spend, Tx};
use simplex::simplicityhl::elements::{Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");

// Fixed asset identifiers: 32 bytes of one value each.
const COLLATERAL: u8 = 0x11;
const PREMIUM: u8 = 0x22;
const SETTLEMENT: u8 = 0x33;
const OTHER: u8 = 0x44;

const EXPIRY: u32 = 1_700_000_000;
const TWO_63: u64 = 1 << 63;

// Selector witnesses.
const SWAP_CHANGE: &str = "Left((30, true))";
const SWAP_NO_CHANGE: &str = "Left((100, false))";
const WITHDRAW: &str = "Right(Left(()))";
const RECLAIM: &str = "Right(Right(()))";

fn word(byte: u8) -> String {
    format!("0x{}", hex::encode([byte; 32]))
}

// Shared script of the reserves and settlement UTXOs, and an unrelated script.
fn script() -> Vec<u8> {
    vec![0x51, 0xaa]
}

fn other_script() -> Vec<u8> {
    vec![0x52, 0xbb]
}

fn input(asset: u8, amount: u64) -> Input {
    Input { asset: [asset; 32], amount, script: script(), ..Default::default() }
}

fn output(asset: u8, amount: u64, script: Vec<u8>) -> Output {
    Output { asset: [asset; 32], amount, script }
}

// Deployment parameters. USER_SIG defaults to an invalid signature, so a test that reaches a
// signature check without supplying a valid one fails.
fn base<'a>(collateral_per_contract: u64, premium_per_collateral: u64) -> Spend<'a> {
    Spend::new(SOURCE)
        .param("COLLATERAL_ASSET", &word(COLLATERAL))
        .param("PREMIUM_ASSET", &word(PREMIUM))
        .param("SETTLEMENT_ASSET", &word(SETTLEMENT))
        .param("COLLATERAL_PER_CONTRACT", &collateral_per_contract.to_string())
        .param("PREMIUM_PER_COLLATERAL", &premium_per_collateral.to_string())
        .param("EXPIRY_TIME", &EXPIRY.to_string())
        .param("USER_KEY", "@PK1")
        .witness("USER_SIG", "@INVALID")
}

fn spend<'a>() -> Spend<'a> {
    base(1000, 5)
}

// A spend whose selector takes a branch that requires the user signature, signed by key 1.
fn authorized<'a>(selector: &str) -> Spend<'a> {
    spend().witness("SELECTOR", selector).witness("USER_SIG", "@SIG1")
}

// Swap with change: c = 30, p = 150; reserves 100 collateral and 1000 premium.
fn swap_change_tx() -> Tx {
    Tx {
        inputs: vec![input(COLLATERAL, 100), input(PREMIUM, 1000)],
        outputs: vec![
            output(COLLATERAL, 70, script()),
            output(PREMIUM, 850, script()),
            output(SETTLEMENT, 30_000, script()),
            output(COLLATERAL, 30, other_script()),
            output(PREMIUM, 150, other_script()),
        ],
        ..Default::default()
    }
}

// Swap without change: c = 100, p = 500, reserves exactly consumed.
fn swap_no_change_tx() -> Tx {
    Tx {
        inputs: vec![input(COLLATERAL, 100), input(PREMIUM, 500)],
        outputs: vec![
            output(SETTLEMENT, 100_000, script()),
            output(COLLATERAL, 100, other_script()),
            output(PREMIUM, 500, other_script()),
        ],
        ..Default::default()
    }
}

// Swap with change and c = 0, p = 0; the settlement amount is `settlement`.
fn zero_exchange_tx(settlement: u64) -> Tx {
    Tx {
        inputs: vec![input(COLLATERAL, 100), input(PREMIUM, 1000)],
        outputs: vec![
            output(COLLATERAL, 100, script()),
            output(PREMIUM, 1000, script()),
            output(SETTLEMENT, settlement, script()),
            output(COLLATERAL, 0, other_script()),
            output(PREMIUM, 0, other_script()),
        ],
        ..Default::default()
    }
}

// Premium product with the high limb nonzero: c = 2^63 and p_avail = 2^63 (multiplier 5 gives
// low limb 2^63 and high limb 2). With multiplier 1 the same transaction is valid.
fn high_limb_tx() -> Tx {
    Tx {
        inputs: vec![input(COLLATERAL, TWO_63), input(PREMIUM, TWO_63)],
        outputs: vec![
            output(SETTLEMENT, TWO_63, script()),
            output(COLLATERAL, TWO_63, other_script()),
            output(PREMIUM, TWO_63, other_script()),
        ],
        ..Default::default()
    }
}

// Settlement withdrawal: one settlement UTXO of 5000, returned unchanged.
fn withdraw_tx() -> Tx {
    Tx {
        inputs: vec![input(SETTLEMENT, 5_000)],
        outputs: vec![output(SETTLEMENT, 5_000, other_script())],
        ..Default::default()
    }
}

// Expiry reclaim with collateral 100 and premium 500 at the given nLockTime.
fn reclaim_tx(locktime: u32) -> Tx {
    Tx {
        locktime,
        inputs: vec![input(COLLATERAL, 100), input(PREMIUM, 500)],
        outputs: vec![
            output(COLLATERAL, 100, other_script()),
            output(PREMIUM, 500, other_script()),
        ],
        ..Default::default()
    }
}

fn confidential_collateral(_tx: &mut Transaction, utxos: &mut Vec<ElementsUtxo>) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    utxos[0].value = confidential::Value::from_commitment(&hex::decode(format!("08{x}")).unwrap())
        .unwrap();
}

// ---- Swap ----

#[test]
fn swap_with_change_accepts() {
    spend().witness("SELECTOR", SWAP_CHANGE).tx(swap_change_tx()).accepts();
}

#[test]
fn swap_with_change_accepts_at_index_one() {
    spend().witness("SELECTOR", SWAP_CHANGE).tx(Tx { index: 1, ..swap_change_tx() }).accepts();
}

#[test]
fn swap_without_change_accepts() {
    spend().witness("SELECTOR", SWAP_NO_CHANGE).tx(swap_no_change_tx()).accepts();
}

#[test]
fn swap_with_change_allows_zero_reserve_change() {
    // c = c_available and p = p_available, so both reserve change outputs are zero.
    let tx = Tx {
        inputs: vec![input(COLLATERAL, 100), input(PREMIUM, 500)],
        outputs: vec![
            output(COLLATERAL, 0, script()),
            output(PREMIUM, 0, script()),
            output(SETTLEMENT, 100_000, script()),
            output(COLLATERAL, 100, other_script()),
            output(PREMIUM, 500, other_script()),
        ],
        ..Default::default()
    };
    spend().witness("SELECTOR", "Left((100, true))").tx(tx).accepts();
}

#[test]
fn zero_exchange_accepts() {
    spend().witness("SELECTOR", "Left((0, true))").tx(zero_exchange_tx(0)).accepts();
}

#[test]
fn zero_multiplier_requires_zero_settlement() {
    // With a zero multiplier, div_mod returns (0, s): only s = 0 satisfies the check.
    base(0, 5).witness("SELECTOR", "Left((0, true))").tx(zero_exchange_tx(0)).accepts();
    base(0, 5).witness("SELECTOR", "Left((0, true))").tx(zero_exchange_tx(1)).rejects();
}

#[test]
fn swap_needs_no_signature_and_no_time_limit() {
    // USER_SIG is invalid (the default), and the lock time is past expiry.
    let tx = Tx { locktime: EXPIRY + 1000, ..swap_change_tx() };
    spend().witness("SELECTOR", SWAP_CHANGE).tx(tx).accepts();
}

#[test]
fn swap_does_not_compare_input_assets() {
    let mut tx = swap_change_tx();
    tx.inputs[0].asset = [OTHER; 32];
    tx.inputs[1].asset = [COLLATERAL; 32];
    spend().witness("SELECTOR", SWAP_CHANGE).tx(tx).accepts();
}

#[test]
fn settlement_must_equal_exchange_times_multiplier() {
    for amount in [29_999u64, 30_001] {
        let mut tx = swap_change_tx();
        tx.outputs[2].amount = amount;
        spend().witness("SELECTOR", SWAP_CHANGE).tx(tx).rejects();
    }
}

#[test]
fn collateral_change_borrow_rejects() {
    // c = 101 exceeds the collateral reserve of 100.
    let tx = Tx {
        inputs: vec![input(COLLATERAL, 100), input(PREMIUM, 1000)],
        outputs: vec![
            output(COLLATERAL, 0, script()),
            output(PREMIUM, 495, script()),
            output(SETTLEMENT, 101_000, script()),
            output(COLLATERAL, 101, other_script()),
            output(PREMIUM, 505, other_script()),
        ],
        ..Default::default()
    };
    spend().witness("SELECTOR", "Left((101, true))").tx(tx).rejects();
}

#[test]
fn premium_change_borrow_rejects() {
    // p = 150 exceeds the premium reserve of 100.
    let tx = Tx {
        inputs: vec![input(COLLATERAL, 100), input(PREMIUM, 100)],
        outputs: vec![
            output(COLLATERAL, 70, script()),
            output(PREMIUM, 0, script()),
            output(SETTLEMENT, 30_000, script()),
            output(COLLATERAL, 30, other_script()),
            output(PREMIUM, 150, other_script()),
        ],
        ..Default::default()
    };
    spend().witness("SELECTOR", SWAP_CHANGE).tx(tx).rejects();
}

#[test]
fn premium_product_high_limb_rejects() {
    base(1, 5).witness("SELECTOR", "Left((9223372036854775808, false))").tx(high_limb_tx()).rejects();
}

#[test]
fn premium_product_control_accepts() {
    // Same transaction with multiplier 1: the product fits in 64 bits, so only the limb check differs.
    base(1, 1).witness("SELECTOR", "Left((9223372036854775808, false))").tx(high_limb_tx()).accepts();
}

#[test]
fn no_change_requires_exact_reserves() {
    // Premium reserve 600 is not consumed by p = 500.
    let premium_left = Tx {
        inputs: vec![input(COLLATERAL, 100), input(PREMIUM, 600)],
        ..swap_no_change_tx()
    };
    spend().witness("SELECTOR", SWAP_NO_CHANGE).tx(premium_left).rejects();

    // Exchange 99 does not consume the collateral reserve of 100; the other amounts are consistent.
    let collateral_left = Tx {
        outputs: vec![
            output(SETTLEMENT, 99_000, script()),
            output(COLLATERAL, 99, other_script()),
            output(PREMIUM, 495, other_script()),
        ],
        ..swap_no_change_tx()
    };
    spend().witness("SELECTOR", "Left((99, false))").tx(collateral_left).rejects();
}

#[test]
fn swap_output_fields_are_enforced() {
    let mutations: Vec<fn(&mut Tx)> = vec![
        |t: &mut Tx| t.outputs[0].asset = [PREMIUM; 32],
        |t: &mut Tx| t.outputs[0].amount = 71,
        |t: &mut Tx| t.outputs[0].script = other_script(),
        |t: &mut Tx| t.outputs[1].amount = 851,
        |t: &mut Tx| t.outputs[1].asset = [COLLATERAL; 32],
        |t: &mut Tx| t.outputs[1].script = other_script(),
        |t: &mut Tx| t.outputs[2].script = other_script(),
        |t: &mut Tx| t.outputs[2].asset = [COLLATERAL; 32],
        |t: &mut Tx| t.outputs[3].asset = [PREMIUM; 32],
        |t: &mut Tx| t.outputs[3].amount = 31,
        |t: &mut Tx| t.outputs[4].amount = 149,
        |t: &mut Tx| t.outputs[4].asset = [COLLATERAL; 32],
        |t: &mut Tx| t.inputs[1].script = other_script(),
    ];
    for mutate in mutations {
        let mut tx = swap_change_tx();
        mutate(&mut tx);
        spend().witness("SELECTOR", SWAP_CHANGE).tx(tx).rejects();
    }
}

#[test]
fn swap_index_must_be_zero_or_one() {
    let mut tx = swap_change_tx();
    tx.inputs.push(input(OTHER, 1));
    tx.index = 2;
    spend().witness("SELECTOR", SWAP_CHANGE).tx(tx).rejects();
}

#[test]
fn confidential_reserve_rejects() {
    let tx = Tx { edit: Some(confidential_collateral), ..swap_change_tx() };
    spend().witness("SELECTOR", SWAP_CHANGE).tx(tx).rejects();
}

// ---- Settlement withdrawal ----

#[test]
fn withdraw_accepts() {
    authorized(WITHDRAW).tx(withdraw_tx()).accepts();
}

#[test]
fn withdraw_requires_user_signature() {
    spend().witness("SELECTOR", WITHDRAW).witness("USER_SIG", "@SIG2").tx(withdraw_tx()).rejects();
    spend().witness("SELECTOR", WITHDRAW).witness("USER_SIG", "@INVALID").tx(withdraw_tx()).rejects();
}

#[test]
fn withdraw_amount_must_match_input() {
    let mut tx = withdraw_tx();
    tx.outputs[0].amount = 4_999;
    authorized(WITHDRAW).tx(tx).rejects();
}

#[test]
fn withdraw_output_must_be_settlement_asset() {
    let mut tx = withdraw_tx();
    tx.outputs[0].asset = [COLLATERAL; 32];
    authorized(WITHDRAW).tx(tx).rejects();
}

#[test]
fn withdraw_input_must_be_settlement_asset() {
    let mut tx = withdraw_tx();
    tx.inputs[0].asset = [COLLATERAL; 32];
    authorized(WITHDRAW).tx(tx).rejects();
}

#[test]
fn withdraw_leaves_other_settlement_utxos_untouched() {
    let tx = Tx {
        inputs: vec![input(SETTLEMENT, 5_000), input(SETTLEMENT, 7_000)],
        ..withdraw_tx()
    };
    authorized(WITHDRAW).tx(tx).accepts();
}

#[test]
fn withdraw_must_execute_at_input_zero() {
    let tx = Tx {
        inputs: vec![input(OTHER, 1), input(SETTLEMENT, 5_000)],
        index: 1,
        ..withdraw_tx()
    };
    authorized(WITHDRAW).tx(tx).rejects();
}

#[test]
fn withdraw_signature_covers_outputs() {
    let mut changed = withdraw_tx();
    changed.outputs.push(output(OTHER, 1, other_script()));
    authorized(WITHDRAW).signed_tx(withdraw_tx()).tx(changed).rejects();
}

// ---- Expiry reclaim ----

#[test]
fn reclaim_at_expiry_accepts() {
    authorized(RECLAIM).tx(reclaim_tx(EXPIRY)).accepts();
}

#[test]
fn reclaim_after_expiry_accepts() {
    authorized(RECLAIM).tx(reclaim_tx(EXPIRY + 1)).accepts();
}

#[test]
fn reclaim_before_expiry_rejects() {
    authorized(RECLAIM).tx(reclaim_tx(EXPIRY - 1)).rejects();
}

#[test]
fn reclaim_zero_locktime_rejects() {
    authorized(RECLAIM).tx(reclaim_tx(0)).rejects();
}

#[test]
fn reclaim_height_locktime_does_not_satisfy_time_expiry() {
    // 1000 is a block height (below 500000000), so the effective time lock is zero.
    authorized(RECLAIM).tx(reclaim_tx(1_000)).rejects();
}

#[test]
fn reclaim_final_sequences_disable_the_lock() {
    let mut tx = reclaim_tx(EXPIRY + 1);
    for i in tx.inputs.iter_mut() {
        i.sequence = 0xffff_ffff;
    }
    authorized(RECLAIM).tx(tx).rejects();
}

#[test]
fn reclaim_requires_user_signature() {
    spend().witness("SELECTOR", RECLAIM).witness("USER_SIG", "@SIG2").tx(reclaim_tx(EXPIRY)).rejects();
    spend().witness("SELECTOR", RECLAIM).witness("USER_SIG", "@INVALID").tx(reclaim_tx(EXPIRY)).rejects();
}

#[test]
fn reclaim_uses_the_configured_user_key() {
    spend()
        .param("USER_KEY", "@PK2")
        .witness("SELECTOR", RECLAIM)
        .witness("USER_SIG", "@SIG1")
        .tx(reclaim_tx(EXPIRY))
        .rejects();
}

#[test]
fn reclaim_amounts_must_match() {
    let mut collateral = reclaim_tx(EXPIRY);
    collateral.outputs[0].amount = 99;
    authorized(RECLAIM).tx(collateral).rejects();

    let mut premium = reclaim_tx(EXPIRY);
    premium.outputs[1].amount = 499;
    authorized(RECLAIM).tx(premium).rejects();
}

#[test]
fn reclaim_reserve_assets_must_be_configured() {
    let mut collateral = reclaim_tx(EXPIRY);
    collateral.inputs[0].asset = [OTHER; 32];
    authorized(RECLAIM).tx(collateral).rejects();

    let mut premium = reclaim_tx(EXPIRY);
    premium.inputs[1].asset = [COLLATERAL; 32];
    authorized(RECLAIM).tx(premium).rejects();
}

#[test]
fn reclaim_inputs_share_one_script() {
    let mut tx = reclaim_tx(EXPIRY);
    tx.inputs[1].script = other_script();
    authorized(RECLAIM).tx(tx).rejects();
}

#[test]
fn reclaim_at_index_one_accepts() {
    authorized(RECLAIM).tx(Tx { index: 1, ..reclaim_tx(EXPIRY) }).accepts();
}

#[test]
fn reclaim_index_must_be_zero_or_one() {
    let mut tx = reclaim_tx(EXPIRY);
    tx.inputs.push(input(OTHER, 1));
    tx.index = 2;
    authorized(RECLAIM).tx(tx).rejects();
}

#[test]
fn reclaim_signature_covers_outputs() {
    let mut changed = reclaim_tx(EXPIRY);
    changed.outputs.push(output(OTHER, 1, other_script()));
    authorized(RECLAIM).signed_tx(reclaim_tx(EXPIRY)).tx(changed).rejects();
}
