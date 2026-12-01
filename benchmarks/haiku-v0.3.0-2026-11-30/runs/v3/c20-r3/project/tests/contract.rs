mod common;
use common::{Input, Output, Spend, Tx};
use simplex::simplicityhl::elements::{SurjectionProof, Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");

// Deployment parameters. Assets are 32-byte IDs filled with one byte value.
const COLL: u8 = 0xaa;
const PREM: u8 = 0xbb;
const SETT: u8 = 0xcc;
const OTHER: u8 = 0x77;
const CPC: &str = "100"; // COLLATERAL_PER_CONTRACT
const PPC: &str = "3"; // PREMIUM_PER_COLLATERAL
const EXPIRY: u32 = 1_700_000_000;

// Script bytes: reserves use INPUT_SCRIPT; recipients use OUT_SCRIPT.
const INPUT_SCRIPT: u8 = 0x51;
const OUT_SCRIPT: u8 = 0x52;
const ANY_SCRIPT: u8 = 0x99;
const NONFINAL: u32 = 0xffff_fffe;
const FINAL: u32 = 0xffff_ffff;

fn lit(byte: u8) -> String {
    format!("0x{}", hex::encode([byte; 32]))
}

fn spend(cpc: &str, selector: &str, sig: &str) -> Spend<'static> {
    Spend::new(SOURCE)
        .param("COLLATERAL_ASSET", &lit(COLL))
        .param("PREMIUM_ASSET", &lit(PREM))
        .param("SETTLEMENT_ASSET", &lit(SETT))
        .param("COLLATERAL_PER_CONTRACT", cpc)
        .param("PREMIUM_PER_COLLATERAL", PPC)
        .param("EXPIRY_TIME", &EXPIRY.to_string())
        .param("USER_PUBLIC_KEY", "@PK1")
        .witness("SELECTOR", selector)
        .witness("USER_SIGHASH_ALL", sig)
}

fn swap(c: u64, change: bool) -> Spend<'static> {
    spend(CPC, &format!("Left(({c}, {change}))"), "@SIG1")
}

fn withdraw() -> Spend<'static> {
    spend(CPC, "Right(Left(()))", "@SIG1")
}

fn reclaim() -> Spend<'static> {
    spend(CPC, "Right(Right(()))", "@SIG1")
}

fn utxo(asset: u8, amount: u64, script: u8) -> Input {
    utxo_seq(asset, amount, script, NONFINAL)
}

fn utxo_seq(asset: u8, amount: u64, script: u8, sequence: u32) -> Input {
    Input { asset: [asset; 32], amount, script: vec![script], sequence, ..Default::default() }
}

fn out(asset: u8, amount: u64, script: u8) -> Output {
    Output { asset: [asset; 32], amount, script: vec![script] }
}

fn tx(inputs: Vec<Input>, outputs: Vec<Output>) -> Tx {
    Tx { inputs, outputs, ..Default::default() }
}

fn with_output(mut t: Tx, index: usize, o: Output) -> Tx {
    t.outputs[index] = o;
    t
}

// Swap with change, c = 5 and p = 15 from reserves 10 and 20.
fn change_tx() -> Tx {
    tx(
        vec![utxo(COLL, 10, INPUT_SCRIPT), utxo(PREM, 20, INPUT_SCRIPT)],
        vec![
            out(COLL, 5, INPUT_SCRIPT),
            out(PREM, 5, INPUT_SCRIPT),
            out(SETT, 500, INPUT_SCRIPT),
            out(COLL, 5, OUT_SCRIPT),
            out(PREM, 15, OUT_SCRIPT),
        ],
    )
}

// Swap without change, c = 10 and p = 30 from reserves 10 and 30.
fn nochange_tx() -> Tx {
    tx(
        vec![utxo(COLL, 10, INPUT_SCRIPT), utxo(PREM, 30, INPUT_SCRIPT)],
        vec![out(SETT, 1000, INPUT_SCRIPT), out(COLL, 10, OUT_SCRIPT), out(PREM, 30, OUT_SCRIPT)],
    )
}

// Settlement withdrawal of 500 settlement units, with an unrelated collateral input.
fn withdraw_tx() -> Tx {
    tx(
        vec![utxo(SETT, 500, INPUT_SCRIPT), utxo(COLL, 7, INPUT_SCRIPT)],
        vec![out(SETT, 500, OUT_SCRIPT)],
    )
}

// Expiry reclaim: 10 collateral and 30 premium, locktime at expiry, nonfinal sequences.
fn reclaim_tx() -> Tx {
    Tx {
        locktime: EXPIRY,
        inputs: vec![utxo(COLL, 10, INPUT_SCRIPT), utxo(PREM, 30, INPUT_SCRIPT)],
        outputs: vec![out(COLL, 10, OUT_SCRIPT), out(PREM, 30, OUT_SCRIPT)],
        ..Default::default()
    }
}

// Makes output 0 confidential, so its explicit amount is missing.
fn confidential_output(tx: &mut Transaction, _utxos: &mut Vec<ElementsUtxo>) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let point = |prefix: &str| hex::decode(format!("{prefix}{x}")).unwrap();
    tx.output[0].asset = confidential::Asset::from_commitment(&point("0a")).unwrap();
    tx.output[0].value = confidential::Value::from_commitment(&point("08")).unwrap();
    tx.output[0].nonce = confidential::Nonce::from_commitment(&point("02")).unwrap();
    let proof = [vec![1, 0, 1], vec![0x11; 64]].concat();
    tx.output[0].witness.surjection_proof = SurjectionProof::from_slice(&proof).unwrap();
}

// ---------- Swap ----------

#[test]
fn swap_with_change_accepts() {
    swap(5, true).tx(change_tx()).accepts();
}

#[test]
fn swap_with_change_accepts_executing_from_input_1() {
    let mut t = change_tx();
    t.index = 1;
    swap(5, true).tx(t).accepts();
}

#[test]
fn swap_with_change_accepts_unconstrained_recipient_scripts() {
    let t = with_output(with_output(change_tx(), 3, out(COLL, 5, ANY_SCRIPT)), 4, out(PREM, 15, 0x98));
    swap(5, true).tx(t).accepts();
}

#[test]
fn swap_ignores_user_signature() {
    swap(5, true).witness("USER_SIGHASH_ALL", "@INVALID").tx(change_tx()).accepts();
}

#[test]
fn swap_has_no_time_restriction() {
    let mut t = change_tx();
    t.locktime = EXPIRY + 1;
    t.inputs[0].sequence = FINAL;
    t.inputs[1].sequence = FINAL;
    swap(5, true).tx(t).accepts();
}

#[test]
fn swap_does_not_compare_input_assets() {
    let mut t = change_tx();
    t.inputs[0].asset = [OTHER; 32];
    t.inputs[1].asset = [OTHER; 32];
    swap(5, true).tx(t).accepts();
    let mut u = nochange_tx();
    u.inputs[0].asset = [OTHER; 32];
    swap(10, false).tx(u).accepts();
}

#[test]
fn swap_with_change_rejects_wrong_collateral_change_amount() {
    swap(5, true).tx(with_output(change_tx(), 0, out(COLL, 4, INPUT_SCRIPT))).rejects();
    swap(5, true).tx(with_output(change_tx(), 0, out(COLL, 6, INPUT_SCRIPT))).rejects();
}

#[test]
fn swap_with_change_rejects_wrong_premium_change_amount() {
    swap(5, true).tx(with_output(change_tx(), 1, out(PREM, 4, INPUT_SCRIPT))).rejects();
    swap(5, true).tx(with_output(change_tx(), 1, out(PREM, 6, INPUT_SCRIPT))).rejects();
}

#[test]
fn swap_with_change_rejects_wrong_reserve_change_scripts() {
    swap(5, true).tx(with_output(change_tx(), 0, out(COLL, 5, OUT_SCRIPT))).rejects();
    swap(5, true).tx(with_output(change_tx(), 1, out(PREM, 5, OUT_SCRIPT))).rejects();
}

#[test]
fn swap_with_change_rejects_wrong_reserve_change_assets() {
    swap(5, true).tx(with_output(change_tx(), 0, out(PREM, 5, INPUT_SCRIPT))).rejects();
    swap(5, true).tx(with_output(change_tx(), 1, out(COLL, 5, INPUT_SCRIPT))).rejects();
}

#[test]
fn swap_with_change_rejects_wrong_settlement_output() {
    swap(5, true).tx(with_output(change_tx(), 2, out(SETT, 499, INPUT_SCRIPT))).rejects();
    swap(5, true).tx(with_output(change_tx(), 2, out(SETT, 501, INPUT_SCRIPT))).rejects();
    swap(5, true).tx(with_output(change_tx(), 2, out(SETT, 500, OUT_SCRIPT))).rejects();
    swap(5, true).tx(with_output(change_tx(), 2, out(COLL, 500, INPUT_SCRIPT))).rejects();
}

#[test]
fn swap_with_change_rejects_wrong_recipient_outputs() {
    swap(5, true).tx(with_output(change_tx(), 3, out(COLL, 4, OUT_SCRIPT))).rejects();
    swap(5, true).tx(with_output(change_tx(), 3, out(PREM, 5, OUT_SCRIPT))).rejects();
    swap(5, true).tx(with_output(change_tx(), 4, out(PREM, 14, OUT_SCRIPT))).rejects();
    swap(5, true).tx(with_output(change_tx(), 4, out(COLL, 15, OUT_SCRIPT))).rejects();
}

#[test]
fn swap_with_change_rejects_collateral_borrow() {
    // c = 11 exceeds the collateral reserve 10; the premium side alone is valid.
    let t = tx(
        vec![utxo(COLL, 10, INPUT_SCRIPT), utxo(PREM, 100, INPUT_SCRIPT)],
        vec![
            out(COLL, 0, INPUT_SCRIPT),
            out(PREM, 67, INPUT_SCRIPT),
            out(SETT, 1100, INPUT_SCRIPT),
            out(COLL, 11, OUT_SCRIPT),
            out(PREM, 33, OUT_SCRIPT),
        ],
    );
    swap(11, true).tx(t).rejects();
}

#[test]
fn swap_with_change_rejects_premium_borrow() {
    // p = 15 exceeds the premium reserve 10; the collateral side alone is valid.
    let t = tx(
        vec![utxo(COLL, 10, INPUT_SCRIPT), utxo(PREM, 10, INPUT_SCRIPT)],
        vec![
            out(COLL, 5, INPUT_SCRIPT),
            out(PREM, 0, INPUT_SCRIPT),
            out(SETT, 500, INPUT_SCRIPT),
            out(COLL, 5, OUT_SCRIPT),
            out(PREM, 15, OUT_SCRIPT),
        ],
    );
    swap(5, true).tx(t).rejects();
}

#[test]
fn swap_without_change_accepts_full_exchange() {
    swap(10, false).tx(nochange_tx()).accepts();
}

#[test]
fn swap_without_change_accepts_unconstrained_scripts() {
    let mut t = nochange_tx();
    t.outputs[1].script = vec![ANY_SCRIPT];
    t.outputs[2].script = vec![0x98];
    swap(10, false).tx(t).accepts();
}

#[test]
fn swap_without_change_rejects_partial_collateral() {
    // Settlement and payouts are consistent with c = 9, but reserve c_available = 10 is not consumed.
    let t = tx(
        vec![utxo(COLL, 10, INPUT_SCRIPT), utxo(PREM, 27, INPUT_SCRIPT)],
        vec![out(SETT, 900, INPUT_SCRIPT), out(COLL, 9, OUT_SCRIPT), out(PREM, 27, OUT_SCRIPT)],
    );
    swap(9, false).tx(t).rejects();
}

#[test]
fn swap_without_change_rejects_partial_premium() {
    let t = tx(
        vec![utxo(COLL, 10, INPUT_SCRIPT), utxo(PREM, 31, INPUT_SCRIPT)],
        vec![out(SETT, 1000, INPUT_SCRIPT), out(COLL, 10, OUT_SCRIPT), out(PREM, 30, OUT_SCRIPT)],
    );
    swap(10, false).tx(t).rejects();
}

#[test]
fn swap_without_change_rejects_wrong_settlement_script() {
    swap(10, false).tx(with_output(nochange_tx(), 0, out(SETT, 1000, OUT_SCRIPT))).rejects();
}

#[test]
fn swap_rejects_mismatched_input_scripts() {
    let mut with = change_tx();
    with.inputs[1].script = vec![OUT_SCRIPT];
    swap(5, true).tx(with).rejects();
    let mut without = nochange_tx();
    without.inputs[1].script = vec![OUT_SCRIPT];
    swap(10, false).tx(without).rejects();
}

#[test]
fn swap_rejects_index_2() {
    let mut t = change_tx();
    t.inputs.push(utxo(OTHER, 1, INPUT_SCRIPT));
    t.index = 2;
    swap(5, true).tx(t).rejects();
}

#[test]
fn swap_rejects_confidential_output() {
    let mut t = change_tx();
    t.edit = Some(confidential_output);
    swap(5, true).tx(t).rejects();
}

#[test]
fn zero_multiplier_requires_zero_exchange_and_zero_settlement() {
    let base = || {
        tx(
            vec![utxo(COLL, 10, INPUT_SCRIPT), utxo(PREM, 20, INPUT_SCRIPT)],
            vec![
                out(COLL, 10, INPUT_SCRIPT),
                out(PREM, 20, INPUT_SCRIPT),
                out(SETT, 0, INPUT_SCRIPT),
                out(COLL, 0, OUT_SCRIPT),
                out(PREM, 0, OUT_SCRIPT),
            ],
        )
    };
    spend("0", "Left((0, true))", "@SIG1").tx(base()).accepts();
    spend("0", "Left((0, true))", "@SIG1").tx(with_output(base(), 2, out(SETT, 5, INPUT_SCRIPT))).rejects();

    // c = 1 cannot satisfy div_mod_64(s, 0) == (1, 0), even with s = 0.
    let one = tx(
        vec![utxo(COLL, 10, INPUT_SCRIPT), utxo(PREM, 20, INPUT_SCRIPT)],
        vec![
            out(COLL, 9, INPUT_SCRIPT),
            out(PREM, 17, INPUT_SCRIPT),
            out(SETT, 0, INPUT_SCRIPT),
            out(COLL, 1, OUT_SCRIPT),
            out(PREM, 3, OUT_SCRIPT),
        ],
    );
    spend("0", "Left((1, true))", "@SIG1").tx(one).rejects();
}

#[test]
fn premium_product_is_128_bit() {
    // With multiplier 1, the product 3 * (2^64 / 3 rounded up) overflows 64 bits.
    let c = 6_148_914_691_236_517_206u64;
    let t = tx(
        vec![utxo(COLL, c, INPUT_SCRIPT), utxo(PREM, 0, INPUT_SCRIPT)],
        vec![out(SETT, c, INPUT_SCRIPT), out(COLL, c, OUT_SCRIPT), out(PREM, 0, OUT_SCRIPT)],
    );
    spend("1", &format!("Left(({c}, false))"), "@SIG1").tx(t).rejects();

    // The largest product that fits, 3 * 6148914691236517205 = 2^64 - 1, is accepted.
    let c = 6_148_914_691_236_517_205u64;
    let p = 18_446_744_073_709_551_615u64;
    let t = tx(
        vec![utxo(COLL, c, INPUT_SCRIPT), utxo(PREM, p, INPUT_SCRIPT)],
        vec![out(SETT, c, INPUT_SCRIPT), out(COLL, c, OUT_SCRIPT), out(PREM, p, OUT_SCRIPT)],
    );
    spend("1", &format!("Left(({c}, false))"), "@SIG1").tx(t).accepts();
}

// ---------- Settlement withdrawal ----------

#[test]
fn withdrawal_accepts_with_signature() {
    withdraw().tx(withdraw_tx()).accepts();
}

#[test]
fn withdrawal_has_no_time_restriction_or_script_constraint() {
    let mut t = withdraw_tx();
    t.locktime = EXPIRY + 1;
    t.inputs[0].sequence = FINAL;
    t.outputs[0].script = vec![ANY_SCRIPT];
    withdraw().tx(t).accepts();
}

#[test]
fn withdrawal_accepts_without_consuming_other_settlement_utxos() {
    let t = tx(
        vec![utxo(SETT, 500, INPUT_SCRIPT), utxo(SETT, 700, INPUT_SCRIPT)],
        vec![out(SETT, 500, OUT_SCRIPT)],
    );
    withdraw().tx(t).accepts();
}

#[test]
fn withdrawal_rejects_wrong_signature() {
    withdraw().witness("USER_SIGHASH_ALL", "@SIG2").tx(withdraw_tx()).rejects();
    withdraw().witness("USER_SIGHASH_ALL", "@INVALID").tx(withdraw_tx()).rejects();
}

#[test]
fn withdrawal_signature_covers_outputs() {
    let mut changed = withdraw_tx();
    changed.outputs.push(out(COLL, 1, OUT_SCRIPT));
    withdraw().signed_tx(withdraw_tx()).tx(changed).rejects();
}

#[test]
fn withdrawal_rejects_wrong_output_amount_or_asset() {
    withdraw().tx(with_output(withdraw_tx(), 0, out(SETT, 499, OUT_SCRIPT))).rejects();
    withdraw().tx(with_output(withdraw_tx(), 0, out(SETT, 501, OUT_SCRIPT))).rejects();
    withdraw().tx(with_output(withdraw_tx(), 0, out(COLL, 500, OUT_SCRIPT))).rejects();
}

#[test]
fn withdrawal_rejects_non_settlement_input_0() {
    let t = tx(vec![utxo(COLL, 500, INPUT_SCRIPT)], vec![out(SETT, 500, OUT_SCRIPT)]);
    withdraw().tx(t).rejects();
}

#[test]
fn withdrawal_rejects_index_1() {
    let mut t = withdraw_tx();
    t.inputs[1] = utxo(SETT, 500, INPUT_SCRIPT);
    t.index = 1;
    withdraw().tx(t).rejects();
}

// ---------- Expiry reclaim ----------

#[test]
fn reclaim_accepts_at_expiry_from_input_0() {
    reclaim().tx(reclaim_tx()).accepts();
}

#[test]
fn reclaim_accepts_after_expiry_from_input_1() {
    let mut t = reclaim_tx();
    t.locktime = EXPIRY + 1;
    t.index = 1;
    reclaim().tx(t).accepts();
}

#[test]
fn reclaim_accepts_unconstrained_output_scripts() {
    let mut t = reclaim_tx();
    t.outputs[0].script = vec![ANY_SCRIPT];
    t.outputs[1].script = vec![0x98];
    reclaim().tx(t).accepts();
}

#[test]
fn reclaim_lock_is_aggregate_over_inputs() {
    // Input 0 is final, but input 1 is nonfinal, so the effective lock time is EXPIRY.
    let mut t = reclaim_tx();
    t.inputs[0].sequence = FINAL;
    reclaim().tx(t).accepts();
}

#[test]
fn reclaim_rejects_before_expiry() {
    let mut t = reclaim_tx();
    t.locktime = EXPIRY - 1;
    reclaim().tx(t).rejects();
}

#[test]
fn reclaim_rejects_when_all_sequences_are_final() {
    let mut t = reclaim_tx();
    t.inputs[0].sequence = FINAL;
    t.inputs[1].sequence = FINAL;
    reclaim().tx(t).rejects();
}

#[test]
fn reclaim_rejects_wrong_signature() {
    reclaim().witness("USER_SIGHASH_ALL", "@SIG2").tx(reclaim_tx()).rejects();
    reclaim().witness("USER_SIGHASH_ALL", "@INVALID").tx(reclaim_tx()).rejects();
}

#[test]
fn reclaim_rejects_mismatched_input_scripts() {
    let mut t = reclaim_tx();
    t.inputs[1].script = vec![OUT_SCRIPT];
    reclaim().tx(t).rejects();
}

#[test]
fn reclaim_rejects_wrong_input_assets() {
    let mut t = reclaim_tx();
    t.inputs[0].asset = [PREM; 32];
    reclaim().tx(t).rejects();
    let mut u = reclaim_tx();
    u.inputs[1].asset = [COLL; 32];
    reclaim().tx(u).rejects();
}

#[test]
fn reclaim_rejects_wrong_output_amount_or_asset() {
    reclaim().tx(with_output(reclaim_tx(), 0, out(COLL, 9, OUT_SCRIPT))).rejects();
    reclaim().tx(with_output(reclaim_tx(), 1, out(PREM, 29, OUT_SCRIPT))).rejects();
    reclaim().tx(with_output(reclaim_tx(), 0, out(PREM, 10, OUT_SCRIPT))).rejects();
}

#[test]
fn reclaim_rejects_index_2() {
    let mut t = reclaim_tx();
    t.inputs.push(utxo(OTHER, 1, INPUT_SCRIPT));
    t.index = 2;
    reclaim().tx(t).rejects();
}
