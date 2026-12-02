mod common;
use common::{Env, Input, Output, Spend, Tx, pubkey, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");
const FIXED_KEY: &str = "0x9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964";
const EPOCH: u32 = 1734967235;
const ZERO: [u8; 32] = [0; 32];

/// Same program with the fixed key replaced by test key 1, whose secret we hold.
fn source() -> String {
    assert!(SOURCE.contains(FIXED_KEY));
    SOURCE.replace(FIXED_KEY, &pubkey(1))
}

/// Independent computation of the specified message from native jets.
fn digest(env: &Env) -> [u8; 32] {
    let mut t = env.jet("version");
    assert_eq!(t.len(), 4);
    t.extend(env.jet("inputs_hash"));
    t.extend(env.jet_at("output_hash", 0).unwrap_or(vec![0; 32]));
    t.extend(env.jet("output_scripts_hash"));
    t.extend(env.jet("input_utxos_hash"));
    let t = sha256(&t);
    let mut m = env.jet("genesis_block_hash");
    m.extend(t);
    m.extend(env.jet("tap_env_hash"));
    let idx = env.jet("current_index");
    assert_eq!(idx.len(), 4);
    m.extend(idx);
    sha256(&m)
}

/// Transaction with lock time `t` (nonfinal input) and a fee of `fee` in asset 0.
fn tx_at(t: u32, fee: u64) -> Tx {
    Tx {
        locktime: t,
        outputs: vec![Output::default(), Output { asset: ZERO, amount: fee, script: vec![] }],
        ..Default::default()
    }
}

fn spend_with(src: &str, tx: Tx) -> Spend<'_> {
    Spend::new(src).witness("SIGNATURE", "@MSG1").message(digest).tx(tx)
}

#[test]
fn accepts_at_fee_boundaries() {
    let s = source();
    // elapsed = 0 -> ceiling 1000
    spend_with(&s, tx_at(EPOCH, 999)).accepts();
    spend_with(&s, tx_at(EPOCH, 0)).accepts();
    // elapsed = 500 -> ceiling 1500
    spend_with(&s, tx_at(EPOCH + 500, 1499)).accepts();
    // maximum lock time: ceiling = 1000 + (u32::MAX - EPOCH)
    let max_ceiling = 1000u64 + (u32::MAX - EPOCH) as u64;
    spend_with(&s, tx_at(u32::MAX, max_ceiling - 1)).accepts();
}

#[test]
fn rejects_fee_at_or_above_ceiling() {
    let s = source();
    spend_with(&s, tx_at(EPOCH, 1000)).rejects();
    spend_with(&s, tx_at(EPOCH + 500, 1500)).rejects();
    spend_with(&s, tx_at(EPOCH + 500, 2000)).rejects();
    let max_ceiling = 1000u64 + (u32::MAX - EPOCH) as u64;
    spend_with(&s, tx_at(u32::MAX, max_ceiling)).rejects();
}

#[test]
fn fee_sums_multiple_zero_asset_fee_outputs() {
    let s = source();
    let tx = |a: u64, b: u64| Tx {
        locktime: EPOCH,
        outputs: vec![
            Output::default(),
            Output { asset: ZERO, amount: a, script: vec![] },
            Output { asset: ZERO, amount: b, script: vec![] },
        ],
        ..Default::default()
    };
    spend_with(&s, tx(500, 499)).accepts();
    spend_with(&s, tx(500, 500)).rejects();
}

#[test]
fn fees_in_other_assets_are_ignored() {
    let s = source();
    let tx = Tx {
        locktime: EPOCH,
        outputs: vec![Output::default(), Output::fee(1_000_000)], // asset [1; 32]
        ..Default::default()
    };
    spend_with(&s, tx).accepts();
}

#[test]
fn rejects_lock_time_before_epoch() {
    let s = source();
    spend_with(&s, tx_at(EPOCH - 1, 0)).rejects();
    // Height-type lock time: effective time is zero -> borrow.
    spend_with(&s, tx_at(1000, 0)).rejects();
    spend_with(&s, tx_at(0, 0)).rejects();
}

#[test]
fn rejects_when_lock_time_not_effective() {
    let s = source();
    // All inputs final: effective lock time is zero even though raw lock time is large.
    let tx = Tx {
        inputs: vec![Input { sequence: 0xffff_ffff, ..Default::default() }],
        ..tx_at(EPOCH + 10, 0)
    };
    spend_with(&s, tx).rejects();
    // One nonfinal input of two suffices to make it effective.
    let tx = Tx {
        inputs: vec![
            Input { sequence: 0xffff_ffff, ..Default::default() },
            Input { txid: [9; 32], sequence: 0xffff_fffe, ..Default::default() },
        ],
        ..tx_at(EPOCH + 10, 0)
    };
    spend_with(&s, tx).accepts();
}

#[test]
fn rejects_bad_signatures() {
    let s = source();
    let tx = || tx_at(EPOCH, 0);
    spend_with(&s, tx()).witness("SIGNATURE", "@MSG2").rejects();
    spend_with(&s, tx()).witness("SIGNATURE", "@SIG1").rejects(); // sig_all_hash, wrong message
    spend_with(&s, tx()).witness("SIGNATURE", "@INVALID").rejects();
    // Deployed key is the fixed one: test key 1 cannot sign for it.
    spend_with(SOURCE, tx()).rejects();
}

#[test]
fn rejects_without_output0() {
    let s = source();
    let tx = Tx { locktime: EPOCH, outputs: vec![], ..Default::default() };
    spend_with(&s, tx).rejects();
}

fn signed_then(executed: Tx) -> bool {
    let s = source();
    Spend::new(&s)
        .witness("SIGNATURE", "@MSG1")
        .message(digest)
        .signed_tx(tx_at(EPOCH + 100, 50))
        .tx(executed)
        .run()
        .map_err(|e| assert_eq!(e.stage, "execution", "{}", e.message))
        .is_ok()
}

#[test]
fn uncommitted_fields_may_change() {
    // Lock time is not signed.
    assert!(signed_then(tx_at(EPOCH + 200, 50)));
    // Fee amount (output1 amount) is not signed; only its script is.
    assert!(signed_then(tx_at(EPOCH + 100, 99)));
    // Asset of a non-zero output (output1) may change: total_fee for asset 0 becomes 0.
    let mut t = tx_at(EPOCH + 100, 50);
    t.outputs[1].asset = [7; 32];
    assert!(signed_then(t));
}

#[test]
fn committed_fields_cannot_change() {
    let base = || tx_at(EPOCH + 100, 50);
    // output0 amount, asset, script
    let mut t = base(); t.outputs[0].amount = 98_999; assert!(!signed_then(t));
    let mut t = base(); t.outputs[0].asset = [3; 32]; assert!(!signed_then(t));
    let mut t = base(); t.outputs[0].script = vec![0x53]; assert!(!signed_then(t));
    // other output scripts
    let mut t = base(); t.outputs[1].script = vec![0x6a]; assert!(!signed_then(t));
    // adding an output changes output_scripts_hash
    let mut t = base(); t.outputs.push(Output { script: vec![], asset: ZERO, amount: 0 }); assert!(!signed_then(t));
    // version
    let mut t = base(); t.version = 3; assert!(!signed_then(t));
    // inputs_hash: sequence and outpoint
    let mut t = base(); t.inputs[0].sequence = 0xffff_fffd; assert!(!signed_then(t));
    let mut t = base(); t.inputs[0].vout = 1; assert!(!signed_then(t));
    // input_utxos_hash: spent amount and script
    let mut t = base(); t.inputs[0].amount = 100_001; assert!(!signed_then(t));
    let mut t = base(); t.inputs[0].script = vec![0x53]; assert!(!signed_then(t));
    // genesis
    let mut t = base(); t.genesis = [5; 32]; assert!(!signed_then(t));
    // tap env (internal key)
    let mut t = base(); t.internal_key = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798"; assert!(!signed_then(t));
    // extra input
    let mut t = base(); t.inputs.push(Input { txid: [9; 32], ..Default::default() }); assert!(!signed_then(t));
}

#[test]
fn current_index_is_committed() {
    let s = source();
    let two = |index: usize| Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        index,
        ..tx_at(EPOCH, 0)
    };
    spend_with(&s, two(1)).accepts();
    Spend::new(&s).witness("SIGNATURE", "@MSG1").message(digest).signed_tx(two(0)).tx(two(1)).rejects();
}
