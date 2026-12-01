mod common;

use common::{Env, Input, Output, Spend, Tx, pubkey, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");
const FIXED_KEY: &str = "0x9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964";
const EPOCH: u32 = 1_734_967_235;
const ASSET0: [u8; 32] = [0; 32];
const ASSET1: [u8; 32] = [1; 32];

/// The fixed key is not a test secret, so signing paths replace only that literal with test key `index`.
fn source_with_test_key(index: usize) -> String {
    assert_eq!(SOURCE.matches(FIXED_KEY).count(), 1, "fixed key literal must occur exactly once");
    SOURCE.replace(FIXED_KEY, &pubkey(index))
}

/// Independent computation of M = H(G || T || E || BE32(i)), T = H(BE32(V) || inputs_hash ||
/// output_hash(0) || output_scripts_hash || input_utxos_hash), from native jets.
fn expected_digest(env: &Env) -> [u8; 32] {
    let mut t = Vec::new();
    t.extend(env.jet("version"));
    t.extend(env.jet("inputs_hash"));
    t.extend(env.jet_at("output_hash", 0).expect("output0 must exist"));
    t.extend(env.jet("output_scripts_hash"));
    t.extend(env.jet("input_utxos_hash"));
    let t = sha256(&t);
    let mut m = Vec::new();
    m.extend(env.jet("genesis_block_hash"));
    m.extend(t);
    m.extend(env.jet("tap_env_hash"));
    m.extend(env.jet("current_index"));
    sha256(&m)
}

/// Signs the custom digest with test key 1 (`@MSG1`) on the test-key copy of the source.
fn spend<'a>() -> Spend<'a> {
    Spend::new(&source_with_test_key(1)).witness("SIG", "@MSG1").message(expected_digest)
}

fn fee_output(asset: [u8; 32], amount: u64) -> Output {
    Output { asset, amount, script: vec![] }
}

/// Default input (nonfinal sequence), output0 in asset 1, and a fee output of `fee` in asset 0.
fn fee_tx(locktime: u32, fee: u64) -> Tx {
    Tx { locktime, outputs: vec![Output::default(), fee_output(ASSET0, fee)], ..Default::default() }
}

fn second_input() -> Input {
    Input { txid: [9; 32], ..Default::default() }
}

// Fee ceiling: ceiling = 1000 + (t - EPOCH), strict fee < ceiling.

#[test]
fn accepts_fee_one_below_ceiling() {
    spend().tx(fee_tx(EPOCH + 100, 1099)).accepts();
}

#[test]
fn rejects_fee_at_ceiling() {
    spend().tx(fee_tx(EPOCH + 100, 1100)).rejects();
}

#[test]
fn rejects_fee_above_ceiling() {
    spend().tx(fee_tx(EPOCH + 100, 1101)).rejects();
}

#[test]
fn epoch_locktime_gives_ceiling_1000() {
    spend().tx(fee_tx(EPOCH, 999)).accepts();
    spend().tx(fee_tx(EPOCH, 1000)).rejects();
}

#[test]
fn rejects_locktime_below_epoch_by_borrow() {
    spend().tx(fee_tx(EPOCH - 1, 0)).rejects();
}

#[test]
fn rejects_height_locktime_with_zero_effective_time() {
    // Raw lock below 500000000 is a height lock, so the effective absolute time is zero and elapsed borrows.
    spend().tx(fee_tx(499_999_999, 0)).rejects();
}

#[test]
fn final_sequence_disables_locktime() {
    let disabled = Tx {
        locktime: EPOCH + 100,
        inputs: vec![Input { sequence: 0xffff_ffff, ..Default::default() }],
        ..fee_tx(0, 0)
    };
    spend().tx(disabled).rejects();
    // Control: the same locktime with a nonfinal sequence is effective.
    spend().tx(fee_tx(EPOCH + 100, 0)).accepts();
}

#[test]
fn max_locktime_gives_large_ceiling() {
    // elapsed = 4294967295 - 1734967235 = 2560000060; ceiling = 2560001060.
    spend().tx(fee_tx(u32::MAX, 2_560_001_059)).accepts();
    spend().tx(fee_tx(u32::MAX, 2_560_001_060)).rejects();
}

#[test]
fn fees_in_other_assets_are_not_counted() {
    let asset0_fee_and_other_fee = Tx {
        locktime: EPOCH + 100,
        outputs: vec![Output::default(), fee_output(ASSET0, 1099), fee_output(ASSET1, 999_999)],
        ..Default::default()
    };
    spend().tx(asset0_fee_and_other_fee).accepts();
    let only_other_fee = Tx {
        locktime: EPOCH + 100,
        outputs: vec![Output::default(), fee_output(ASSET1, 999_999)],
        ..Default::default()
    };
    spend().tx(only_other_fee).accepts();
}

// Signature coverage: output0 in full, output scripts, inputs, version, genesis, index. Not locktime.

#[test]
fn signature_commits_to_output0_amount() {
    let base = fee_tx(EPOCH + 100, 1099);
    let mut changed = base.clone();
    changed.outputs[0].amount = 98_999;
    spend().signed_tx(base).tx(changed).rejects();
}

#[test]
fn signature_commits_to_output0_script() {
    let base = fee_tx(EPOCH + 100, 1099);
    let mut changed = base.clone();
    changed.outputs[0].script = vec![0x53];
    spend().signed_tx(base).tx(changed).rejects();
}

#[test]
fn signature_commits_to_later_output_scripts() {
    let base = fee_tx(EPOCH + 100, 1099);
    let mut changed = base.clone();
    changed.outputs[1].script = vec![0x51];
    spend().signed_tx(base).tx(changed).rejects();
}

#[test]
fn later_output_amounts_and_assets_are_not_committed() {
    let base = fee_tx(EPOCH + 100, 500);
    spend().signed_tx(base.clone()).tx(fee_tx(EPOCH + 100, 1099)).accepts();
    let mut asset_changed = fee_tx(EPOCH + 100, 1099);
    asset_changed.outputs[1].asset = ASSET1;
    spend().signed_tx(base).tx(asset_changed).accepts();
}

#[test]
fn signature_omits_locktime() {
    // Signed with a larger ceiling, executed with a smaller ceiling that the fee still satisfies.
    spend().signed_tx(fee_tx(EPOCH + 1000, 1099)).tx(fee_tx(EPOCH + 100, 1099)).accepts();
    // The same signature cannot cover a lower locktime whose ceiling the fee exceeds.
    spend().signed_tx(fee_tx(EPOCH + 100, 1099)).tx(fee_tx(EPOCH, 1099)).rejects();
}

#[test]
fn signature_commits_to_inputs() {
    let base = fee_tx(EPOCH + 100, 1099);
    let mut more = base.clone();
    more.inputs.push(second_input());
    spend().signed_tx(base).tx(more.clone()).rejects();
    spend().tx(more).accepts();
}

#[test]
fn signature_commits_to_version() {
    let base = fee_tx(EPOCH + 100, 1099);
    let mut other = base.clone();
    other.version = 1;
    spend().signed_tx(base).tx(other).rejects();
}

#[test]
fn signature_commits_to_genesis() {
    let base = fee_tx(EPOCH + 100, 1099);
    let mut other = base.clone();
    other.genesis = [1; 32];
    spend().signed_tx(base).tx(other).rejects();
}

#[test]
fn signature_commits_to_executing_index() {
    let mut two = fee_tx(EPOCH + 100, 1099);
    two.inputs.push(second_input());
    spend().tx(two.clone()).accepts();
    let mut at_second = two.clone();
    at_second.index = 1;
    spend().signed_tx(two).tx(at_second).rejects();
}

#[test]
fn rejects_missing_output0() {
    let base = fee_tx(EPOCH + 100, 1099);
    let mut none = base.clone();
    none.outputs.clear();
    spend().signed_tx(base).tx(none).rejects();
}

// Signature validity.

#[test]
fn rejects_wrong_key_invalid_and_non_digest_signatures() {
    let tx = fee_tx(EPOCH + 100, 1099);
    Spend::new(&source_with_test_key(1)).witness("SIG", "@MSG2").message(expected_digest).tx(tx.clone()).rejects();
    Spend::new(&source_with_test_key(1)).witness("SIG", "@INVALID").message(expected_digest).tx(tx.clone()).rejects();
    Spend::new(&source_with_test_key(1)).witness("SIG", "@SIG1").tx(tx).rejects();
}

#[test]
fn fixed_key_rejects_signature_from_test_secret() {
    // The literal key is not test key 1, so the test secret's signature must fail against it.
    Spend::new(SOURCE).witness("SIG", "@MSG1").message(expected_digest).tx(fee_tx(EPOCH + 100, 1099)).rejects();
}

#[test]
fn missing_signature_fails_at_satisfaction() {
    let err = Spend::new(&source_with_test_key(1))
        .tx(fee_tx(EPOCH + 100, 1099))
        .run()
        .expect_err("a spend without a signature must not run");
    assert_eq!(err.stage, "satisfaction", "unexpected failure: {}", err.message);
}
