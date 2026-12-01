mod common;
use common::{Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::simplicity::bitcoin::secp256k1::{Scalar, Secp256k1, XOnlyPublicKey};
use std::cell::Cell;

const SOURCE: &str = include_str!("../simf/contract.simf");
const INTERNAL: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

// Asset tags (each asset is 32 bytes of this byte).
const CA: u8 = 0xc1;
const PA: u8 = 0xb2;
const BN: u8 = 0xb3;
const LN: u8 = 0x1e;
const OTHER: u8 = 0x77;

// Deployment: C=1000, P=1000, R=1000 bps => I=100, T=1100, Q(I)=10. E=500.
// Scripts: PH=[52], LA=[53], LF=[54], FA=[55], FF=[56] (param = SHA256 of those bytes).

const ACCEPT: &str = "Left(Left(()))";
const CANCEL: &str = "Left(Right(()))";

fn partial(debt: u64, x: u64) -> String {
    format!("Right(Left(Left(({debt},{x}))))")
}
fn full(debt: u64) -> String {
    format!("Right(Left(Right({debt})))")
}
fn liquidate(debt: u64) -> String {
    format!("Right(Right({debt}))")
}

/// Spend with the fixed deployment parameters and the given selector witness.
fn spend<'a>(selector: &str) -> Spend<'a> {
    let script = |bytes: &[u8]| format!("0x{}", hex::encode(sha256(bytes)));
    let asset = |tag: u8| format!("0x{}", hex::encode([tag; 32]));
    Spend::new(SOURCE)
        .param("CA", &asset(CA))
        .param("C", "1000")
        .param("PA", &asset(PA))
        .param("P", "1000")
        .param("R", "1000")
        .param("E", "500")
        .param("BN", &asset(BN))
        .param("LN", &asset(LN))
        .param("PH", &script(&[0x52]))
        .param("LA", &script(&[0x53]))
        .param("LF", &script(&[0x54]))
        .param("FA", &script(&[0x55]))
        .param("FF", &script(&[0x56]))
        .witness("SEL", selector)
}

/// Executing tapleaf hash of the program, read from the native environment through the
/// `message` hook (called before execution, with the environment of the same program).
fn leaf() -> [u8; 32] {
    let cell = Cell::new([0u8; 32]);
    let _ = spend(ACCEPT)
        .message(|env| {
            let bytes: Vec<u8> = env.jet("tapleaf_hash");
            cell.set(bytes.try_into().unwrap());
            [0u8; 32]
        })
        .run();
    cell.get()
}

fn tagged(tag: &str, parts: &[&[u8]]) -> [u8; 32] {
    let t = sha256(tag.as_bytes());
    let mut data = Vec::new();
    data.extend_from_slice(&t);
    data.extend_from_slice(&t);
    for p in parts {
        data.extend_from_slice(p);
    }
    sha256(&data)
}

fn tapdata(value: u64) -> [u8; 32] {
    let mut word = [0u8; 32];
    word[24..].copy_from_slice(&value.to_be_bytes());
    tagged("TapData", &[&word[..]])
}

fn tapbranch(a: [u8; 32], b: [u8; 32]) -> [u8; 32] {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    tagged("TapBranch", &[&lo[..], &hi[..]])
}

/// P2TR script 0x5120||tweaked_x of the state (active, debt) under the executing leaf.
/// Its script hash is S(active, debt).
fn state(l: [u8; 32], active: bool, debt: u64) -> Vec<u8> {
    let root = tapbranch(tapbranch(l, tapdata(active as u64)), tapdata(debt));
    let secp = Secp256k1::new();
    let key = XOnlyPublicKey::from_slice(&hex::decode(INTERNAL).unwrap()).unwrap();
    let tweak = Scalar::from_be_bytes(tagged("TapTweak", &[&key.serialize()[..], &root[..]])).unwrap();
    let (tweaked, _) = key.add_tweak(&secp, &tweak).unwrap();
    [vec![0x51, 0x20], tweaked.serialize().to_vec()].concat()
}

fn input(asset: u8, amount: u64, script: Vec<u8>) -> Input {
    Input { asset: [asset; 32], amount, script, ..Default::default() }
}

fn output(asset: u8, amount: u64, script: Vec<u8>) -> Output {
    Output { asset: [asset; 32], amount, script }
}

fn tx(index: usize, inputs: Vec<Input>, outputs: Vec<Output>) -> Tx {
    Tx { index, inputs, outputs, ..Default::default() }
}

fn burn() -> Vec<u8> {
    vec![0x6a, 0x01, 0x42]
}

fn anything() -> Vec<u8> {
    vec![0x51]
}

// ---------- acceptance ----------

fn accept_tx(l: [u8; 32]) -> Tx {
    tx(
        0,
        vec![input(CA, 1000, state(l, false, 1100)), input(LN, 1, anything())],
        vec![
            output(CA, 1000, state(l, true, 1100)),
            output(PA, 1000, vec![0x52]),
            output(LN, 1, anything()),
        ],
    )
}

#[test]
fn accept_succeeds() {
    let l = leaf();
    spend(ACCEPT).tx(accept_tx(l)).accepts();
}

#[test]
fn accept_ignores_unconstrained_nft_scripts() {
    let l = leaf();
    let mut t = accept_tx(l);
    t.inputs[1].script = vec![0x99];
    t.outputs[2].script = vec![0x98, 0x97];
    spend(ACCEPT).tx(t).accepts();
}

#[test]
fn accept_rejects_active_input_state() {
    let l = leaf();
    let mut t = accept_tx(l);
    t.inputs[0].script = state(l, true, 1100);
    spend(ACCEPT).tx(t).rejects();
}

#[test]
fn accept_rejects_wrong_output_state() {
    let l = leaf();
    let mut t = accept_tx(l);
    t.outputs[0].script = state(l, false, 1100);
    spend(ACCEPT).tx(t).rejects();
}

#[test]
fn accept_rejects_collateral_amounts() {
    let l = leaf();
    let mut t = accept_tx(l);
    t.outputs[0].amount = 999;
    spend(ACCEPT).tx(t).rejects();
    let mut t = accept_tx(l);
    t.inputs[0].amount = 999;
    spend(ACCEPT).tx(t).rejects();
}

#[test]
fn accept_rejects_wrong_collateral_asset() {
    let l = leaf();
    let mut t = accept_tx(l);
    t.inputs[0].asset = [OTHER; 32];
    spend(ACCEPT).tx(t).rejects();
}

#[test]
fn accept_rejects_principal_amount_or_script() {
    let l = leaf();
    let mut t = accept_tx(l);
    t.outputs[1].amount = 999;
    spend(ACCEPT).tx(t).rejects();
    let mut t = accept_tx(l);
    t.outputs[1].script = vec![0x57];
    spend(ACCEPT).tx(t).rejects();
}

#[test]
fn accept_rejects_lender_nft_not_preserved() {
    let l = leaf();
    let mut t = accept_tx(l);
    t.outputs[2].amount = 2;
    spend(ACCEPT).tx(t).rejects();
    let mut t = accept_tx(l);
    t.inputs[1].asset = [OTHER; 32];
    spend(ACCEPT).tx(t).rejects();
}

#[test]
fn accept_rejects_non_zero_index() {
    let l = leaf();
    let mut t = accept_tx(l);
    t.index = 1;
    spend(ACCEPT).tx(t).rejects();
}

// ---------- cancellation ----------

fn cancel_tx(l: [u8; 32]) -> Tx {
    tx(
        0,
        vec![
            input(CA, 1000, state(l, false, 1100)),
            input(LN, 1, anything()),
            input(BN, 1, anything()),
        ],
        vec![output(LN, 1, burn()), output(BN, 1, burn())],
    )
}

#[test]
fn cancel_succeeds() {
    let l = leaf();
    spend(CANCEL).tx(cancel_tx(l)).accepts();
}

#[test]
fn cancel_ignores_unchecked_extra_output() {
    let l = leaf();
    let mut t = cancel_tx(l);
    t.outputs.push(output(OTHER, 5, anything()));
    spend(CANCEL).tx(t).accepts();
}

#[test]
fn cancel_rejects_active_input_state() {
    let l = leaf();
    let mut t = cancel_tx(l);
    t.inputs[0].script = state(l, true, 1100);
    spend(CANCEL).tx(t).rejects();
}

#[test]
fn cancel_rejects_non_burn_outputs() {
    let l = leaf();
    let mut t = cancel_tx(l);
    t.outputs[0].script = anything();
    spend(CANCEL).tx(t).rejects();
    let mut t = cancel_tx(l);
    t.outputs[1].script = anything();
    spend(CANCEL).tx(t).rejects();
}

#[test]
fn cancel_rejects_wrong_nft_amount_or_asset() {
    let l = leaf();
    let mut t = cancel_tx(l);
    t.outputs[0].amount = 2;
    spend(CANCEL).tx(t).rejects();
    let mut t = cancel_tx(l);
    t.inputs[1].amount = 2;
    spend(CANCEL).tx(t).rejects();
    let mut t = cancel_tx(l);
    t.inputs[2].asset = [OTHER; 32];
    spend(CANCEL).tx(t).rejects();
}

#[test]
fn cancel_rejects_non_zero_index() {
    let l = leaf();
    let mut t = cancel_tx(l);
    t.index = 1;
    spend(CANCEL).tx(t).rejects();
}

// ---------- partial repayment ----------

// d=1100 (nothing paid), x=300: collateral 1000 - U(300)=272 -> 728 at S(true,800).
// lender 300 - protocol 10 = 290 at LA; protocol 10 at FF (protocol_total == Q(I)).
fn partial_unpaid_tx(l: [u8; 32]) -> Tx {
    tx(
        1,
        vec![
            input(BN, 1, anything()),
            input(CA, 1000, state(l, true, 1100)),
            input(PA, 500, vec![0x53]),
            input(PA, 500, vec![0x55]),
        ],
        vec![
            output(BN, 1, anything()),
            output(CA, 728, state(l, true, 800)),
            output(PA, 290, vec![0x53]),
            output(PA, 10, vec![0x56]),
        ],
    )
}

// d=1050 (paid 50), x=200: protocol active. U(50)=45 -> c=955; U(200)=181 -> 774 at S(true,850).
// Lender 200 - 5 = 195 -> 500+195 = 695 at LA; protocol 5 -> 100+5 = 105 at FF.
fn partial_protocol_active_tx(l: [u8; 32]) -> Tx {
    tx(
        1,
        vec![
            input(BN, 1, anything()),
            input(CA, 955, state(l, true, 1050)),
            input(PA, 500, vec![0x53]),
            input(PA, 100, vec![0x55]),
        ],
        vec![
            output(BN, 1, anything()),
            output(CA, 774, state(l, true, 850)),
            output(PA, 695, vec![0x53]),
            output(PA, 105, vec![0x56]),
        ],
    )
}

// d=1000 (paid 100 = I): protocol_paid == Q(I), so no protocol-vault checks at all.
// c=910 (U(100)=90). Output 3 and input 3 are unchecked. Lender 200 -> 700 at LA.
fn partial_protocol_final_tx(l: [u8; 32]) -> Tx {
    tx(
        1,
        vec![
            input(BN, 1, anything()),
            input(CA, 910, state(l, true, 1000)),
            input(PA, 500, vec![0x53]),
            input(OTHER, 1, anything()),
        ],
        vec![
            output(BN, 1, anything()),
            output(CA, 729, state(l, true, 800)),
            output(PA, 700, vec![0x53]),
            output(OTHER, 1, vec![0x52]),
        ],
    )
}

#[test]
fn partial_unpaid_succeeds() {
    let l = leaf();
    spend(&partial(1100, 300)).tx(partial_unpaid_tx(l)).accepts();
}

#[test]
fn partial_protocol_active_succeeds() {
    let l = leaf();
    spend(&partial(1050, 200)).tx(partial_protocol_active_tx(l)).accepts();
}

#[test]
fn partial_protocol_final_skips_protocol_vault_checks() {
    let l = leaf();
    spend(&partial(1000, 200)).tx(partial_protocol_final_tx(l)).accepts();
}

#[test]
fn partial_rejects_zero_or_full_repayment() {
    let l = leaf();
    spend(&partial(1100, 0)).tx(partial_unpaid_tx(l)).rejects();
    spend(&partial(1100, 1100)).tx(partial_unpaid_tx(l)).rejects();
}

#[test]
fn partial_rejects_wrong_collateral_release_or_state() {
    let l = leaf();
    let mut t = partial_unpaid_tx(l);
    t.outputs[1].amount = 727;
    spend(&partial(1100, 300)).tx(t).rejects();
    let mut t = partial_unpaid_tx(l);
    t.outputs[1].script = state(l, true, 799);
    spend(&partial(1100, 300)).tx(t).rejects();
}

#[test]
fn partial_rejects_wrong_borrower_nft() {
    let l = leaf();
    let mut t = partial_unpaid_tx(l);
    t.outputs[0].amount = 0;
    spend(&partial(1100, 300)).tx(t).rejects();
}

#[test]
fn partial_rejects_wrong_lender_output() {
    let l = leaf();
    let mut t = partial_protocol_active_tx(l);
    t.outputs[2].amount = 694;
    spend(&partial(1050, 200)).tx(t).rejects();
    let mut t = partial_protocol_active_tx(l);
    t.outputs[2].script = vec![0x54];
    spend(&partial(1050, 200)).tx(t).rejects();
}

#[test]
fn partial_rejects_wrong_protocol_vault_when_active() {
    let l = leaf();
    let mut t = partial_protocol_active_tx(l);
    t.outputs[3].amount = 11;
    spend(&partial(1050, 200)).tx(t).rejects();
    let mut t = partial_protocol_active_tx(l);
    t.outputs[3].script = vec![0x55];
    spend(&partial(1050, 200)).tx(t).rejects();
    let mut t = partial_protocol_active_tx(l);
    t.inputs[3].script = anything();
    spend(&partial(1050, 200)).tx(t).rejects();
}

#[test]
fn partial_rejects_collateral_validation_failure() {
    let l = leaf();
    let mut t = partial_unpaid_tx(l);
    t.inputs[1].amount = 999;
    spend(&partial(1100, 300)).tx(t).rejects();
}

#[test]
fn partial_rejects_selector_debt_mismatch() {
    let l = leaf();
    spend(&partial(1050, 200)).tx(partial_unpaid_tx(l)).rejects();
}

#[test]
fn partial_rejects_inconsistent_rounding_on_next_installment() {
    // After the accepted partial(1050,200), the state is collateral 774, debt 850.
    // Validation at 850: U(250)=227, so 774+227=1001 != 1000: the next step is rejected.
    let l = leaf();
    let mut t = partial_protocol_active_tx(l);
    t.inputs[1] = input(CA, 774, state(l, true, 850));
    spend(&partial(850, 100)).tx(t).rejects();
}

// ---------- full repayment ----------

// d=1100, x=1100: lender 1100-10 = 1090 at LF (d==x); protocol 10 at FF. BN burned.
fn full_unpaid_tx(l: [u8; 32]) -> Tx {
    tx(
        1,
        vec![
            input(BN, 1, anything()),
            input(CA, 1000, state(l, true, 1100)),
            input(PA, 0, vec![0x53]),
            input(PA, 0, vec![0x55]),
        ],
        vec![
            output(BN, 1, burn()),
            output(PA, 1090, vec![0x54]),
            output(PA, 10, vec![0x56]),
        ],
    )
}

// d=1050, x=1050: protocol active. Lender 500+1045=1545 at LF; protocol 100+5=105 at FF.
fn full_protocol_active_tx(l: [u8; 32]) -> Tx {
    tx(
        1,
        vec![
            input(BN, 1, anything()),
            input(CA, 955, state(l, true, 1050)),
            input(PA, 500, vec![0x53]),
            input(PA, 100, vec![0x55]),
        ],
        vec![
            output(BN, 1, burn()),
            output(PA, 1545, vec![0x54]),
            output(PA, 105, vec![0x56]),
        ],
    )
}

// d=1000, x=1000: protocol final, unchecked. Lender 500+1000=1500 at LF.
fn full_protocol_final_tx(l: [u8; 32]) -> Tx {
    tx(
        1,
        vec![
            input(BN, 1, anything()),
            input(CA, 910, state(l, true, 1000)),
            input(PA, 500, vec![0x53]),
            input(OTHER, 1, anything()),
        ],
        vec![
            output(BN, 1, burn()),
            output(PA, 1500, vec![0x54]),
            output(OTHER, 1, vec![0x52]),
        ],
    )
}

// d=0, x=0: validation gives c=0 (U(1100)=1000). Lender 500+0 at LF. No d>0 check exists.
fn full_zero_debt_tx(l: [u8; 32]) -> Tx {
    tx(
        1,
        vec![
            input(BN, 1, anything()),
            input(CA, 0, state(l, true, 0)),
            input(PA, 500, vec![0x53]),
            input(OTHER, 1, anything()),
        ],
        vec![output(BN, 1, burn()), output(PA, 500, vec![0x54])],
    )
}

#[test]
fn full_unpaid_succeeds_at_any_locktime() {
    let l = leaf();
    spend(&full(1100)).tx(full_unpaid_tx(l)).accepts();
    let mut t = full_unpaid_tx(l);
    t.locktime = 10_000;
    spend(&full(1100)).tx(t).accepts();
}

#[test]
fn full_protocol_active_succeeds() {
    let l = leaf();
    spend(&full(1050)).tx(full_protocol_active_tx(l)).accepts();
}

#[test]
fn full_protocol_final_succeeds() {
    let l = leaf();
    spend(&full(1000)).tx(full_protocol_final_tx(l)).accepts();
}

#[test]
fn full_zero_debt_is_not_rejected_by_predicate() {
    let l = leaf();
    spend(&full(0)).tx(full_zero_debt_tx(l)).accepts();
}

#[test]
fn full_rejects_missing_burn_or_wrong_burn_amount() {
    let l = leaf();
    let mut t = full_unpaid_tx(l);
    t.outputs[0].script = anything();
    spend(&full(1100)).tx(t).rejects();
    let mut t = full_unpaid_tx(l);
    t.outputs[0].amount = 2;
    spend(&full(1100)).tx(t).rejects();
    let mut t = full_unpaid_tx(l);
    t.inputs[0].asset = [OTHER; 32];
    spend(&full(1100)).tx(t).rejects();
}

#[test]
fn full_rejects_wrong_final_vault_scripts() {
    let l = leaf();
    let mut t = full_unpaid_tx(l);
    t.outputs[1].script = vec![0x53];
    spend(&full(1100)).tx(t).rejects();
    let mut t = full_protocol_active_tx(l);
    t.outputs[2].script = vec![0x55];
    spend(&full(1050)).tx(t).rejects();
}

#[test]
fn full_rejects_wrong_protocol_amount_or_input() {
    let l = leaf();
    let mut t = full_protocol_active_tx(l);
    t.outputs[2].amount = 104;
    spend(&full(1050)).tx(t).rejects();
    let mut t = full_protocol_active_tx(l);
    t.inputs[3].script = anything();
    spend(&full(1050)).tx(t).rejects();
}

#[test]
fn full_rejects_selector_debt_mismatch() {
    let l = leaf();
    spend(&full(1050)).tx(full_unpaid_tx(l)).rejects();
}

// ---------- liquidation ----------

// d=1000, c=910, LN burned. Executes at input 0; the lock is the transaction locktime.
fn liquidation_tx(l: [u8; 32]) -> Tx {
    Tx {
        locktime: 500,
        ..tx(
            0,
            vec![input(CA, 910, state(l, true, 1000)), input(LN, 1, anything())],
            vec![output(LN, 1, burn())],
        )
    }
}

#[test]
fn liquidate_at_threshold_succeeds() {
    let l = leaf();
    spend(&liquidate(1000)).tx(liquidation_tx(l)).accepts();
}

#[test]
fn liquidate_above_threshold_succeeds() {
    let l = leaf();
    let mut t = liquidation_tx(l);
    t.locktime = 1000;
    spend(&liquidate(1000)).tx(t).accepts();
}

#[test]
fn liquidate_below_threshold_rejects() {
    let l = leaf();
    let mut t = liquidation_tx(l);
    t.locktime = 499;
    spend(&liquidate(1000)).tx(t).rejects();
}

#[test]
fn liquidate_without_height_lock_rejects() {
    let l = leaf();
    let mut t = liquidation_tx(l);
    t.locktime = 0;
    spend(&liquidate(1000)).tx(t).rejects();
}

#[test]
fn liquidate_final_sequences_disable_lock_and_reject() {
    let l = leaf();
    let mut t = liquidation_tx(l);
    for i in t.inputs.iter_mut() {
        i.sequence = 0xffff_ffff;
    }
    spend(&liquidate(1000)).tx(t).rejects();
}

#[test]
fn liquidate_rejects_missing_burn() {
    let l = leaf();
    let mut t = liquidation_tx(l);
    t.outputs[0].script = anything();
    spend(&liquidate(1000)).tx(t).rejects();
}

#[test]
fn liquidate_rejects_wrong_nft_or_collateral() {
    let l = leaf();
    let mut t = liquidation_tx(l);
    t.inputs[1].amount = 2;
    spend(&liquidate(1000)).tx(t).rejects();
    let mut t = liquidation_tx(l);
    t.inputs[1].asset = [OTHER; 32];
    spend(&liquidate(1000)).tx(t).rejects();
    let mut t = liquidation_tx(l);
    t.inputs[0].amount = 911;
    spend(&liquidate(1000)).tx(t).rejects();
}

#[test]
fn liquidate_rejects_selector_debt_mismatch() {
    let l = leaf();
    spend(&liquidate(1100)).tx(liquidation_tx(l)).rejects();
}

#[test]
fn liquidate_rejects_non_zero_index() {
    let l = leaf();
    let mut t = liquidation_tx(l);
    t.index = 1;
    spend(&liquidate(1000)).tx(t).rejects();
}
