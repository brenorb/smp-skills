mod common;
use common::{Env, Input, Output, Spend, Tx, pubkey, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Independent construction of H(P || inputs_hash || input_utxos_hash || output_hash(i) || BE32(i)).
fn digest(env: &Env) -> [u8; 32] {
    let g = env.jet("genesis_block_hash");
    let i = env.jet("current_index");
    let mut b = Vec::new();
    b.extend(&g);
    b.extend(&g);
    b.extend(env.jet("version"));
    b.extend(env.jet("lock_time"));
    b.extend(env.jet("tap_env_hash"));
    b.extend(env.jet("inputs_hash"));
    b.extend(env.jet("input_utxos_hash"));
    let idx = u32::from_be_bytes(i.clone().try_into().unwrap());
    b.extend(env.jet_at("output_hash", idx).unwrap());
    b.extend(&i);
    sha256(&b)
}

fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("SIGNATURE", "@MSG1").message(digest)
}

fn two_inputs() -> Vec<Input> {
    vec![Input::default(), Input { txid: [9; 32], ..Default::default() }]
}

#[test]
fn key_is_a() {
    assert_eq!(
        pubkey(1).trim_start_matches("0x"),
        "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798"
    );
}

#[test]
fn accepts_valid_signature() {
    spend().accepts();
    spend().tx(Tx { version: 3, ..Default::default() }).signed_tx(Tx { version: 3, ..Default::default() }).accepts();
}

#[test]
fn accepts_at_nonzero_index() {
    let tx = Tx {
        inputs: two_inputs(),
        outputs: vec![Output::default(), Output { amount: 5, ..Default::default() }, Output::fee(1_000)],
        index: 1,
        ..Default::default()
    };
    spend().tx(tx.clone()).signed_tx(tx).accepts();
}

#[test]
fn rejects_bad_signatures() {
    spend().witness("SIGNATURE", "@MSG2").rejects();
    spend().witness("SIGNATURE", "@INVALID").rejects();
    // native sig_all_hash is not the message
    Spend::new(SOURCE).witness("SIGNATURE", "@SIG1").rejects();
}

#[test]
fn rejects_missing_indexed_output() {
    let tx = Tx {
        inputs: two_inputs(),
        outputs: vec![Output::default()],
        index: 1,
        ..Default::default()
    };
    // signature is irrelevant: output does not exist
    Spend::new(SOURCE).witness("SIGNATURE", "@MSG1").message(|_| [0u8; 32]).tx(tx).rejects();
}

#[test]
fn commits_to_indexed_output() {
    for out in [
        Output { amount: 98_000, ..Default::default() },
        Output { script: vec![0x53], ..Default::default() },
        Output { asset: [2; 32], ..Default::default() },
    ] {
        let changed = Tx { outputs: vec![out, Output::fee(1_000)], ..Default::default() };
        spend().signed_tx(Tx::default()).tx(changed).rejects();
    }
}

#[test]
fn does_not_commit_to_other_outputs() {
    let more = Tx {
        outputs: vec![Output::default(), Output { amount: 7, script: vec![0x77], ..Default::default() }, Output::fee(500)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(more).accepts();
    let fewer = Tx { outputs: vec![Output::default()], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(fewer).accepts();
}

#[test]
fn commits_to_all_inputs() {
    let more = Tx { inputs: two_inputs(), ..Default::default() };
    spend().signed_tx(Tx::default()).tx(more.clone()).rejects();
    spend().signed_tx(more.clone()).tx(more.clone()).accepts();
    // sequence of another input
    let seq = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], sequence: 7, ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(more.clone()).tx(seq).rejects();
    // spent utxo of another input
    let utxo = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], amount: 5, ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(more).tx(utxo).rejects();
}

#[test]
fn commits_to_version_locktime_index_genesis_env() {
    spend().signed_tx(Tx::default()).tx(Tx { version: 1, ..Default::default() }).rejects();
    spend().signed_tx(Tx::default()).tx(Tx { locktime: 5, ..Default::default() }).rejects();
    spend().signed_tx(Tx::default()).tx(Tx { genesis: [7; 32], ..Default::default() }).rejects();
    let pk2: &'static str = Box::leak(pubkey(2).trim_start_matches("0x").to_string().into_boxed_str());
    spend().signed_tx(Tx::default()).tx(Tx { internal_key: pk2, ..Default::default() }).rejects();
    let a = Tx { inputs: two_inputs(), index: 0, ..Default::default() };
    let b = Tx { inputs: two_inputs(), index: 1, ..Default::default() };
    spend().signed_tx(a).tx(b).rejects();
}

#[test]
fn does_not_commit_to_issuances() {
    let base = Tx { inputs: two_inputs(), ..Default::default() };
    let issued = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], issuance: Some(10), ..Default::default() }],
        ..Default::default()
    };
    spend().signed_tx(base).tx(issued).accepts();
}
