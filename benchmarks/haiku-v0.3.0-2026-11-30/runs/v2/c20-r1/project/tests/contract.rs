mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Configured assets (deployment parameters) and test constants.
const COLL: [u8; 32] = [0x11; 32];
const PREM: [u8; 32] = [0x22; 32];
const SETT: [u8; 32] = [0x33; 32];
const OTHER: [u8; 32] = [0x99; 32];
const K: u64 = 1000; // COLLATERAL_PER_CONTRACT
const PPC: u64 = 3; // PREMIUM_PER_COLLATERAL
const EXPIRY: u32 = 1_700_000_000; // EXPIRY_TIME

fn asset_lit(b: u8) -> String {
    format!("0x{}", format!("{b:02x}").repeat(32))
}

/// Base instance: user key = test key 1, user signature = valid signature by key 1.
fn base() -> Spend<'static> {
    Spend::new(SOURCE)
        .param("COLLATERAL_ASSET", &asset_lit(0x11))
        .param("PREMIUM_ASSET", &asset_lit(0x22))
        .param("SETTLEMENT_ASSET", &asset_lit(0x33))
        .param("COLLATERAL_PER_CONTRACT", &K.to_string())
        .param("PREMIUM_PER_COLLATERAL", &PPC.to_string())
        .param("EXPIRY_TIME", &EXPIRY.to_string())
        .param("USER_KEY", "@PK1")
        .witness("USER_SIGHASH_ALL", "@SIG1")
}

fn out(asset: [u8; 32], amount: u64, script: u8) -> Output {
    Output { asset, amount, script: vec![script] }
}

/// Reserve inputs: input 0 = collateral reserve, input 1 = premium reserve, same script.
fn reserves(c_available: u64, p_available: u64) -> Vec<Input> {
    vec![
        Input { asset: COLL, amount: c_available, ..Default::default() },
        Input { asset: PREM, amount: p_available, vout: 1, ..Default::default() },
    ]
}

fn reserves_with(f: impl FnOnce(&mut Vec<Input>)) -> Vec<Input> {
    let mut v = reserves(10, 20);
    f(&mut v);
    v
}

/// Valid swap with change for c=5, p=15 from reserves (10, 20).
fn change_outputs() -> Vec<Output> {
    vec![
        out(COLL, 5, 0x51),    // 0: collateral change c_avail - c
        out(PREM, 5, 0x51),    // 1: premium change p_avail - p
        out(SETT, 5000, 0x51), // 2: settlement s = c * K, input 0's script
        out(COLL, 5, 0x52),    // 3: collateral recipient
        out(PREM, 15, 0x53),   // 4: premium recipient
    ]
}

fn change_outputs_with(f: impl FnOnce(&mut Vec<Output>)) -> Vec<Output> {
    let mut v = change_outputs();
    f(&mut v);
    v
}

fn swap_spend(selector: &str, index: usize, inputs: Vec<Input>, outputs: Vec<Output>) -> Spend<'static> {
    base().witness("SELECTOR", selector).tx(Tx { index, inputs, outputs, ..Default::default() })
}

fn change_spend(outputs: Vec<Output>) -> Spend<'static> {
    swap_spend("Left((5, true))", 0, reserves(10, 20), outputs)
}

// ---------- Swap: acceptance ----------

#[test]
fn swap_with_change_accepts_at_index_0() {
    change_spend(change_outputs()).accepts();
}

#[test]
fn swap_with_change_accepts_at_index_1() {
    swap_spend("Left((5, true))", 1, reserves(10, 20), change_outputs()).accepts();
}

#[test]
fn swap_without_change_accepts_exact_reserves() {
    swap_spend(
        "Left((10, false))",
        0,
        reserves(10, 30),
        vec![out(SETT, 10000, 0x51), out(COLL, 10, 0x52), out(PREM, 30, 0x53)],
    )
    .accepts();
}

#[test]
fn swap_with_change_accepts_zero_changes() {
    swap_spend(
        "Left((10, true))",
        0,
        reserves(10, 30),
        vec![
            out(COLL, 0, 0x51),
            out(PREM, 0, 0x51),
            out(SETT, 10000, 0x51),
            out(COLL, 10, 0x52),
            out(PREM, 30, 0x53),
        ],
    )
    .accepts();
}

#[test]
fn swap_zero_multiplier_accepts_zero_settlement() {
    base()
        .param("COLLATERAL_PER_CONTRACT", "0")
        .witness("SELECTOR", "Left((0, true))")
        .tx(Tx {
            inputs: reserves(7, 5),
            outputs: vec![
                out(COLL, 7, 0x51),
                out(PREM, 5, 0x51),
                out(SETT, 0, 0x51),
                out(COLL, 0, 0x52),
                out(PREM, 0, 0x53),
            ],
            ..Default::default()
        })
        .accepts();
}

#[test]
fn swap_needs_no_user_signature_and_no_time_limit() {
    base()
        .witness("USER_SIGHASH_ALL", "@INVALID")
        .witness("SELECTOR", "Left((5, true))")
        .tx(Tx { locktime: 2_000_000_000, inputs: reserves(10, 20), outputs: change_outputs(), ..Default::default() })
        .accepts();
}

#[test]
fn swap_does_not_compare_input_asset_ids() {
    let inputs = reserves_with(|v| {
        v[0].asset = OTHER;
        v[1].asset = OTHER;
    });
    swap_spend("Left((5, true))", 0, inputs, change_outputs()).accepts();
}

#[test]
fn swap_accepts_unconstrained_recipient_scripts() {
    change_spend(change_outputs_with(|o| {
        o[3].script = vec![0x60];
        o[4].script = vec![0x61];
    }))
    .accepts();
}

// ---------- Swap: rejection ----------

#[test]
fn swap_rejects_input1_script_differing() {
    let inputs = reserves_with(|v| v[1].script = vec![0x52]);
    swap_spend("Left((5, true))", 0, inputs, change_outputs()).rejects();
}

#[test]
fn swap_rejects_current_index_2() {
    let mut inputs = reserves(10, 20);
    inputs.push(Input::default());
    swap_spend("Left((5, true))", 2, inputs, change_outputs()).rejects();
}

#[test]
fn swap_rejects_product_with_nonzero_high_limb() {
    // 2^63 * 3 needs more than 64 bits.
    swap_spend(
        "Left((9223372036854775808, true))",
        0,
        reserves(10, 20),
        change_outputs(),
    )
    .rejects();
}

#[test]
fn swap_change_rejects_collateral_borrow() {
    // c = 11 > c_available = 10; premium is fine (33 <= 50).
    swap_spend(
        "Left((11, true))",
        0,
        reserves(10, 50),
        vec![
            out(COLL, 0, 0x51),
            out(PREM, 17, 0x51),
            out(SETT, 11000, 0x51),
            out(COLL, 11, 0x52),
            out(PREM, 33, 0x53),
        ],
    )
    .rejects();
}

#[test]
fn swap_change_rejects_premium_borrow() {
    // p = 15 > p_available = 10; collateral is fine (5 <= 10).
    swap_spend(
        "Left((5, true))",
        0,
        reserves(10, 10),
        vec![
            out(COLL, 5, 0x51),
            out(PREM, 0, 0x51),
            out(SETT, 5000, 0x51),
            out(COLL, 5, 0x52),
            out(PREM, 15, 0x53),
        ],
    )
    .rejects();
}

#[test]
fn swap_change_rejects_wrong_collateral_change_amount() {
    change_spend(change_outputs_with(|o| o[0].amount = 4)).rejects();
}

#[test]
fn swap_change_rejects_collateral_change_script() {
    change_spend(change_outputs_with(|o| o[0].script = vec![0x52])).rejects();
}

#[test]
fn swap_change_rejects_collateral_change_asset() {
    change_spend(change_outputs_with(|o| o[0].asset = PREM)).rejects();
}

#[test]
fn swap_change_rejects_wrong_premium_change_amount() {
    change_spend(change_outputs_with(|o| o[1].amount = 4)).rejects();
}

#[test]
fn swap_change_rejects_premium_change_asset() {
    change_spend(change_outputs_with(|o| o[1].asset = COLL)).rejects();
}

#[test]
fn swap_change_rejects_premium_change_script() {
    change_spend(change_outputs_with(|o| o[1].script = vec![0x54])).rejects();
}

#[test]
fn swap_rejects_settlement_not_multiple_of_multiplier() {
    change_spend(change_outputs_with(|o| o[2].amount = 5001)).rejects();
}

#[test]
fn swap_rejects_settlement_quantity_mismatch() {
    change_spend(change_outputs_with(|o| o[2].amount = 4000)).rejects();
}

#[test]
fn swap_rejects_settlement_script_mismatch() {
    change_spend(change_outputs_with(|o| o[2].script = vec![0x52])).rejects();
}

#[test]
fn swap_rejects_settlement_asset_mismatch() {
    change_spend(change_outputs_with(|o| o[2].asset = COLL)).rejects();
}

#[test]
fn swap_rejects_wrong_collateral_recipient_amount() {
    change_spend(change_outputs_with(|o| o[3].amount = 4)).rejects();
}

#[test]
fn swap_rejects_collateral_recipient_asset() {
    change_spend(change_outputs_with(|o| o[3].asset = PREM)).rejects();
}

#[test]
fn swap_rejects_wrong_premium_recipient_amount() {
    change_spend(change_outputs_with(|o| o[4].amount = 14)).rejects();
}

#[test]
fn swap_rejects_premium_recipient_asset() {
    change_spend(change_outputs_with(|o| o[4].asset = COLL)).rejects();
}

#[test]
fn swap_change_rejects_missing_output() {
    let mut o = change_outputs();
    o.pop();
    change_spend(o).rejects();
}

#[test]
fn swap_without_change_rejects_c_not_equal_available() {
    swap_spend(
        "Left((5, false))",
        0,
        reserves(10, 30),
        vec![out(SETT, 5000, 0x51), out(COLL, 5, 0x52), out(PREM, 15, 0x53)],
    )
    .rejects();
}

#[test]
fn swap_without_change_rejects_p_not_equal_available() {
    swap_spend(
        "Left((10, false))",
        0,
        reserves(10, 20),
        vec![out(SETT, 10000, 0x51), out(COLL, 10, 0x52), out(PREM, 30, 0x53)],
    )
    .rejects();
}

#[test]
fn swap_zero_multiplier_rejects_nonzero_settlement() {
    base()
        .param("COLLATERAL_PER_CONTRACT", "0")
        .witness("SELECTOR", "Left((0, true))")
        .tx(Tx {
            inputs: reserves(7, 5),
            outputs: vec![
                out(COLL, 7, 0x51),
                out(PREM, 5, 0x51),
                out(SETT, 1, 0x51),
                out(COLL, 0, 0x52),
                out(PREM, 0, 0x53),
            ],
            ..Default::default()
        })
        .rejects();
}

// ---------- Settlement withdrawal ----------

fn settle_in(amount: u64) -> Input {
    Input { asset: SETT, amount, script: vec![0x55], ..Default::default() }
}

fn withdraw_spend(index: usize, inputs: Vec<Input>, outputs: Vec<Output>) -> Spend<'static> {
    base().witness("SELECTOR", "Right(Left(()))").tx(Tx { index, inputs, outputs, ..Default::default() })
}

fn withdraw_default() -> Spend<'static> {
    withdraw_spend(0, vec![settle_in(5000)], vec![out(SETT, 5000, 0x54)])
}

#[test]
fn withdraw_accepts() {
    withdraw_default().accepts();
}

#[test]
fn withdraw_accepts_any_output_script_and_unconsumed_settlement_utxos() {
    let inputs = vec![settle_in(5000), Input { vout: 1, ..settle_in(777) }];
    withdraw_spend(0, inputs, vec![out(SETT, 5000, 0x57)]).accepts();
}

#[test]
fn withdraw_accepts_any_locktime() {
    for locktime in [1, 2_000_000_000] {
        base()
            .witness("SELECTOR", "Right(Left(()))")
            .tx(Tx { locktime, inputs: vec![settle_in(5000)], outputs: vec![out(SETT, 5000, 0x54)], ..Default::default() })
            .accepts();
    }
}

#[test]
fn withdraw_rejects_other_key_signature() {
    withdraw_default().witness("USER_SIGHASH_ALL", "@SIG2").rejects();
}

#[test]
fn withdraw_rejects_invalid_signature() {
    withdraw_default().witness("USER_SIGHASH_ALL", "@INVALID").rejects();
}

#[test]
fn withdraw_signature_covers_output_script() {
    let signed = Tx { inputs: vec![settle_in(5000)], outputs: vec![out(SETT, 5000, 0x54)], ..Default::default() };
    let changed = Tx { inputs: vec![settle_in(5000)], outputs: vec![out(SETT, 5000, 0x58)], ..Default::default() };
    base()
        .witness("SELECTOR", "Right(Left(()))")
        .signed_tx(signed)
        .tx(changed)
        .rejects();
}

#[test]
fn withdraw_rejects_output_amount_mismatch() {
    withdraw_spend(0, vec![settle_in(5000)], vec![out(SETT, 4999, 0x54)]).rejects();
}

#[test]
fn withdraw_rejects_output_asset_mismatch() {
    withdraw_spend(0, vec![settle_in(5000)], vec![out(COLL, 5000, 0x54)]).rejects();
}

#[test]
fn withdraw_rejects_input_asset_not_settlement() {
    withdraw_spend(0, vec![Input { asset: COLL, amount: 5000, script: vec![0x55], ..Default::default() }], vec![out(SETT, 5000, 0x54)])
        .rejects();
}

#[test]
fn withdraw_rejects_executing_at_index_1() {
    let inputs = vec![settle_in(5000), Input { vout: 1, ..settle_in(777) }];
    withdraw_spend(1, inputs, vec![out(SETT, 5000, 0x54)]).rejects();
}

// ---------- Expiry reclaim ----------

fn reclaim_inputs() -> Vec<Input> {
    vec![
        Input { asset: COLL, amount: 100, script: vec![0x55], ..Default::default() },
        Input { asset: PREM, amount: 300, script: vec![0x55], vout: 1, ..Default::default() },
    ]
}

fn reclaim_outputs() -> Vec<Output> {
    vec![out(COLL, 100, 0x56), out(PREM, 300, 0x57)]
}

fn reclaim_spend(index: usize, locktime: u32, inputs: Vec<Input>, outputs: Vec<Output>) -> Spend<'static> {
    base()
        .witness("SELECTOR", "Right(Right(()))")
        .tx(Tx { index, locktime, inputs, outputs, ..Default::default() })
}

fn reclaim_default() -> Spend<'static> {
    reclaim_spend(0, EXPIRY, reclaim_inputs(), reclaim_outputs())
}

#[test]
fn reclaim_accepts_at_expiry() {
    reclaim_default().accepts();
}

#[test]
fn reclaim_accepts_after_expiry_at_index_1() {
    reclaim_spend(1, 1_800_000_000, reclaim_inputs(), reclaim_outputs()).accepts();
}

#[test]
fn reclaim_accepts_unconstrained_output_scripts() {
    reclaim_spend(0, EXPIRY, reclaim_inputs(), vec![out(COLL, 100, 0x60), out(PREM, 300, 0x61)]).accepts();
}

#[test]
fn reclaim_rejects_one_second_before_expiry() {
    reclaim_spend(0, EXPIRY - 1, reclaim_inputs(), reclaim_outputs()).rejects();
}

#[test]
fn reclaim_rejects_final_sequences() {
    let mut inputs = reclaim_inputs();
    for i in inputs.iter_mut() {
        i.sequence = 0xffff_ffff;
    }
    reclaim_spend(0, EXPIRY, inputs, reclaim_outputs()).rejects();
}

#[test]
fn reclaim_rejects_other_key_signature() {
    reclaim_default().witness("USER_SIGHASH_ALL", "@SIG2").rejects();
}

#[test]
fn reclaim_rejects_invalid_signature() {
    reclaim_default().witness("USER_SIGHASH_ALL", "@INVALID").rejects();
}

#[test]
fn reclaim_signature_covers_outputs() {
    let signed = Tx { locktime: EXPIRY, inputs: reclaim_inputs(), outputs: reclaim_outputs(), ..Default::default() };
    let changed = Tx {
        locktime: EXPIRY,
        inputs: reclaim_inputs(),
        outputs: vec![out(COLL, 100, 0x56), out(PREM, 300, 0x58)],
        ..Default::default()
    };
    base().witness("SELECTOR", "Right(Right(()))").signed_tx(signed).tx(changed).rejects();
}

#[test]
fn reclaim_rejects_input1_script_differing() {
    let mut inputs = reclaim_inputs();
    inputs[1].script = vec![0x58];
    reclaim_spend(0, EXPIRY, inputs, reclaim_outputs()).rejects();
}

#[test]
fn reclaim_rejects_input0_asset_mismatch() {
    let mut inputs = reclaim_inputs();
    inputs[0].asset = PREM;
    reclaim_spend(0, EXPIRY, inputs, reclaim_outputs()).rejects();
}

#[test]
fn reclaim_rejects_input1_asset_mismatch() {
    let mut inputs = reclaim_inputs();
    inputs[1].asset = COLL;
    reclaim_spend(0, EXPIRY, inputs, reclaim_outputs()).rejects();
}

#[test]
fn reclaim_rejects_collateral_output_amount() {
    reclaim_spend(0, EXPIRY, reclaim_inputs(), vec![out(COLL, 99, 0x56), out(PREM, 300, 0x57)]).rejects();
}

#[test]
fn reclaim_rejects_premium_output_asset() {
    reclaim_spend(0, EXPIRY, reclaim_inputs(), vec![out(COLL, 100, 0x56), out(COLL, 300, 0x57)]).rejects();
}

#[test]
fn reclaim_rejects_current_index_2() {
    let mut inputs = reclaim_inputs();
    inputs.push(Input::default());
    reclaim_spend(2, EXPIRY, inputs, reclaim_outputs()).rejects();
}
