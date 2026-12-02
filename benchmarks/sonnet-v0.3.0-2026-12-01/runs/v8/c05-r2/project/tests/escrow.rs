mod common;
use common::{Input, Output, Spend, Tx, pubkey};

const SOURCE: &str = include_str!("../simf/contract.simf");

fn spend<'a>() -> Spend<'a> {
    // flattened source (modules inlined) is needed because contract.simf imports crate modules
    Spend::new(SOURCE)
}

fn tx_seq(seqs: &[u32], index: usize) -> Tx {
    Tx {
        inputs: seqs.iter().map(|s| Input { sequence: *s, ..Default::default() }).collect(),
        index,
        ..Default::default()
    }
}

fn recover<'a>(sig: &str) -> Spend<'a> {
    spend().witness("PATH", &format!("Right({sig})"))
}

fn coop<'a>(a: &str, b: &str, c: &str) -> Spend<'a> {
    spend().witness("PATH", &format!("Left(({a}, {b}, {c}))"))
}

#[test]
fn fixed_keys_are_the_requested_ones() {
    assert_eq!(pubkey(1), "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
    assert_eq!(pubkey(2), "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5");
    assert_eq!(pubkey(3), "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9");
}

#[test]
fn cooperation_with_any_two_accepts() {
    coop("Some(@SIG1)", "Some(@SIG2)", "None").accepts();
    coop("Some(@SIG1)", "None", "Some(@SIG3)").accepts();
    coop("None", "Some(@SIG2)", "Some(@SIG3)").accepts();
}

#[test]
fn cooperation_has_no_time_restriction() {
    for tx in [
        Tx::default(),
        tx_seq(&[0], 0),
        tx_seq(&[0xffffffff], 0),
        Tx { version: 1, ..Tx::default() },
        Tx { locktime: 7, ..Tx::sequence(0) },
    ] {
        coop("Some(@SIG1)", "Some(@SIG2)", "None").tx(tx).accepts();
    }
}

#[test]
fn cooperation_wrong_count_rejects() {
    coop("None", "None", "None").rejects();
    coop("Some(@SIG1)", "None", "None").rejects();
    coop("None", "Some(@SIG2)", "None").rejects();
    coop("None", "None", "Some(@SIG3)").rejects();
    coop("Some(@SIG1)", "Some(@SIG2)", "Some(@SIG3)").rejects();
}

#[test]
fn cooperation_bad_signatures_reject() {
    // invalid extra signature alongside two valid ones
    coop("Some(@SIG1)", "Some(@SIG2)", "Some(@INVALID)").rejects();
    // invalid signature in a counted slot
    coop("Some(@INVALID)", "Some(@SIG2)", "None").rejects();
    coop("Some(@SIG1)", "None", "Some(@INVALID)").rejects();
    // signature from the wrong key in a slot
    coop("Some(@SIG2)", "Some(@SIG1)", "None").rejects();
    coop("Some(@SIG1)", "Some(@SIG1)", "None").rejects();
    coop("Some(@SIG4)", "Some(@SIG2)", "None").rejects();
    coop("None", "Some(@SIG3)", "Some(@SIG2)").rejects();
}

#[test]
fn cooperation_signature_covers_the_transaction() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    coop("Some(@SIG1)", "Some(@SIG2)", "None").signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn recovery_boundary() {
    recover("@SIG1").tx(Tx::sequence(1000)).accepts();
    recover("@SIG1").tx(Tx::sequence(1001)).accepts();
    recover("@SIG1").tx(Tx::sequence(65535)).accepts();
    recover("@SIG1").tx(Tx::sequence(999)).rejects();
    recover("@SIG1").tx(Tx::sequence(0)).rejects();
}

#[test]
fn recovery_uses_aggregate_distance_from_another_input() {
    // current input (index 0) is young, input 1 carries the distance
    recover("@SIG1").tx(tx_seq(&[0, 1000], 0)).accepts();
    // current input is old, another is young: still the maximum
    recover("@SIG1").tx(tx_seq(&[1000, 0], 1)).accepts();
    recover("@SIG1").tx(tx_seq(&[500, 999], 0)).rejects();
    recover("@SIG1").tx(tx_seq(&[500, 1000, 3], 2)).accepts();
}

#[test]
fn recovery_sequence_flags() {
    // disable flag (bit 31) set: input does not qualify
    recover("@SIG1").tx(Tx::sequence(0x8000_0000 | 1000)).rejects();
    // time unit flag (bit 22) set: input does not qualify
    recover("@SIG1").tx(Tx::sequence(0x0040_0000 | 1000)).rejects();
    // non-qualifying inputs are ignored; a qualifying one still counts
    recover("@SIG1").tx(tx_seq(&[0x8000_0000 | 5000, 1000], 0)).accepts();
    recover("@SIG1").tx(tx_seq(&[0x0040_0000 | 5000, 999], 0)).rejects();
    // only the low 16 bits are the distance; other bits (16..21) are ignored
    recover("@SIG1").tx(Tx::sequence(0x003f_0000 | 1000)).accepts();
    recover("@SIG1").tx(Tx::sequence(0x0001_0000 | 999)).rejects();
    recover("@SIG1").tx(Tx::sequence(0x0001_0000)).rejects();
}

#[test]
fn recovery_requires_version_two() {
    recover("@SIG1").tx(Tx { version: 1, ..Tx::sequence(1000) }).rejects();
    recover("@SIG1").tx(Tx { version: 0, ..Tx::sequence(1000) }).rejects();
    recover("@SIG1").tx(Tx { version: 3, ..Tx::sequence(1000) }).accepts();
}

#[test]
fn recovery_only_sender_signature() {
    recover("@SIG2").tx(Tx::sequence(1000)).rejects();
    recover("@SIG3").tx(Tx::sequence(1000)).rejects();
    recover("@INVALID").tx(Tx::sequence(1000)).rejects();
    recover("@SIG1").signed_tx(Tx::sequence(1000)).tx(Tx { locktime: 0, outputs: vec![Output { amount: 5, ..Default::default() }, Output::fee(99_995)], ..Tx::sequence(1000) }).rejects();
}

#[test]
fn recovery_has_no_locktime_or_finality_requirement() {
    recover("@SIG1").tx(Tx { locktime: 0, ..Tx::sequence(1000) }).accepts();
    recover("@SIG1").tx(Tx { locktime: 600_000_000, ..Tx::sequence(1000) }).accepts();
}

#[test]
fn escrow_has_no_unilateral_path() {
    recover("@SIG3").tx(Tx::sequence(60000)).rejects();
    coop("None", "None", "Some(@SIG3)").rejects();
}
