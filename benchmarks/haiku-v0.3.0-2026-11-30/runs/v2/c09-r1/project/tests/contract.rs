mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Witness literals. Key n of the fixture is secret n: @SIG1 = key A, @SIG2 = key B, @SIG3 = key C.
const INHERIT: &str = "Left(@SIG1)";
const COLD: &str = "Right(Left(@SIG2))";
const REFRESH: &str = "Right(Right(@SIG3))";

fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
}

// Relative block lock of 26000 blocks: bit31 and bit22 clear, low 16 bits = 26000.
const BLOCKS_26000: u32 = 26000;

// Refresh transaction: output0 keeps the input script 0x51; output1 is the default fee.
fn refresh_tx() -> Tx {
    Tx {
        outputs: vec![Output { script: vec![0x51], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    }
}

// ---- fixture sanity -------------------------------------------------------

#[test]
fn fixture_keys_match_task_literals() {
    assert_eq!(common::pubkey(1), "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
    assert_eq!(common::pubkey(2), "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5");
    assert_eq!(common::pubkey(3), "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9");
}

// ---- inheritance (key A) --------------------------------------------------

#[test]
fn inheritance_accepts_at_and_above_threshold() {
    spend().witness("VAULT_ACTION", INHERIT).tx(Tx::sequence(25920)).accepts();
    spend().witness("VAULT_ACTION", INHERIT).tx(Tx::sequence(BLOCKS_26000)).accepts();
    spend().witness("VAULT_ACTION", INHERIT).tx(Tx::sequence(0xffff)).accepts();
}

#[test]
fn inheritance_accepts_when_unrestricted_bits_16_to_21_are_set() {
    // bits 16..21 are not constrained; only bit31, bit22 and the low 16 bits are.
    spend().witness("VAULT_ACTION", INHERIT).tx(Tx::sequence(0x003f_0000 | BLOCKS_26000)).accepts();
}

#[test]
fn inheritance_accepts_with_version_3_and_other_fields_changed() {
    let tx = Tx {
        version: 3,
        locktime: 500,
        inputs: vec![
            Input { sequence: BLOCKS_26000, ..Default::default() },
            Input { sequence: 0, amount: 7, ..Default::default() },
        ],
        outputs: vec![Output { amount: 50_000, ..Default::default() }, Output::fee(50_000)],
        ..Default::default()
    };
    spend().witness("VAULT_ACTION", INHERIT).tx(tx).accepts();
}

#[test]
fn inheritance_uses_the_executing_input_not_another_input() {
    // Input 0 is disabled, input 1 carries the qualifying delay and executes.
    let tx = Tx {
        inputs: vec![
            Input { sequence: 0xffff_fffe, ..Default::default() },
            Input { sequence: BLOCKS_26000, ..Default::default() },
        ],
        index: 1,
        ..Default::default()
    };
    spend().witness("VAULT_ACTION", INHERIT).tx(tx).accepts();
}

#[test]
fn inheritance_rejects_delay_below_threshold() {
    spend().witness("VAULT_ACTION", INHERIT).tx(Tx::sequence(25919)).rejects();
    spend().witness("VAULT_ACTION", INHERIT).tx(Tx::sequence(0)).rejects();
}

#[test]
fn inheritance_rejects_disabled_sequence() {
    // bit31 set: relative lock disabled, even with a large low-16 value.
    spend().witness("VAULT_ACTION", INHERIT).tx(Tx::sequence(0x8000_0000 | BLOCKS_26000)).rejects();
    spend().witness("VAULT_ACTION", INHERIT).tx(Tx::sequence(0xffff_ffff)).rejects();
    spend().witness("VAULT_ACTION", INHERIT).tx(Tx::sequence(0xffff_fffe)).rejects();
}

#[test]
fn inheritance_rejects_time_based_sequence() {
    // bit22 set: time units, not blocks.
    spend().witness("VAULT_ACTION", INHERIT).tx(Tx::sequence(0x0040_0000 | BLOCKS_26000)).rejects();
    spend().witness("VAULT_ACTION", INHERIT).tx(Tx::sequence(0x0040_ffff)).rejects();
}

#[test]
fn inheritance_rejects_version_below_2() {
    let tx = Tx { version: 1, ..Tx::sequence(BLOCKS_26000) };
    spend().witness("VAULT_ACTION", INHERIT).tx(tx).rejects();
}

#[test]
fn inheritance_ignores_other_inputs_delay() {
    // Input 0 (executing) is disabled; input 1 has a large delay. Must reject.
    let tx = Tx {
        inputs: vec![
            Input { sequence: 0xffff_fffe, ..Default::default() },
            Input { sequence: 0xffff, ..Default::default() },
        ],
        index: 0,
        ..Default::default()
    };
    spend().witness("VAULT_ACTION", INHERIT).tx(tx).rejects();
}

#[test]
fn inheritance_rejects_wrong_or_invalid_signature() {
    spend().witness("VAULT_ACTION", "Left(@SIG2)").tx(Tx::sequence(BLOCKS_26000)).rejects();
    spend().witness("VAULT_ACTION", "Left(@SIG3)").tx(Tx::sequence(BLOCKS_26000)).rejects();
    spend().witness("VAULT_ACTION", "Left(@INVALID)").tx(Tx::sequence(BLOCKS_26000)).rejects();
}

#[test]
fn inheritance_signature_covers_sequence() {
    spend()
        .witness("VAULT_ACTION", INHERIT)
        .signed_tx(Tx::sequence(BLOCKS_26000))
        .tx(Tx::sequence(BLOCKS_26000 + 1))
        .rejects();
}

#[test]
fn inheritance_signature_covers_outputs() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Tx::sequence(BLOCKS_26000)
    };
    spend()
        .witness("VAULT_ACTION", INHERIT)
        .signed_tx(Tx::sequence(BLOCKS_26000))
        .tx(changed)
        .rejects();
}

// ---- cold spend (key B) ----------------------------------------------------

#[test]
fn cold_accepts_default_transaction() {
    spend().witness("VAULT_ACTION", COLD).accepts();
}

#[test]
fn cold_accepts_without_any_timelock_or_version_requirement() {
    spend().witness("VAULT_ACTION", COLD).tx(Tx::sequence(0)).accepts();
    spend().witness("VAULT_ACTION", COLD).tx(Tx::sequence(0x0040_0001)).accepts();
    spend().witness("VAULT_ACTION", COLD).tx(Tx { version: 1, ..Default::default() }).accepts();
}

#[test]
fn cold_accepts_arbitrary_outputs_and_extra_inputs() {
    let tx = Tx {
        locktime: 77,
        inputs: vec![Input::default(), Input { txid: [9; 32], amount: 5, ..Default::default() }],
        outputs: vec![
            Output { amount: 1, script: vec![0x53], ..Default::default() },
            Output { amount: 2, script: vec![0x54], ..Default::default() },
            Output::fee(3),
        ],
        ..Default::default()
    };
    spend().witness("VAULT_ACTION", COLD).tx(tx).accepts();
}

#[test]
fn cold_rejects_wrong_or_invalid_signature() {
    spend().witness("VAULT_ACTION", "Right(Left(@SIG1))").rejects();
    spend().witness("VAULT_ACTION", "Right(Left(@SIG3))").rejects();
    spend().witness("VAULT_ACTION", "Right(Left(@INVALID))").rejects();
}

#[test]
fn cold_signature_covers_outputs() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    spend().witness("VAULT_ACTION", COLD).signed_tx(Tx::default()).tx(changed).rejects();
}

// ---- refresh (hot key C) --------------------------------------------------

#[test]
fn refresh_accepts_two_outputs_with_unchanged_script_and_fee() {
    spend().witness("VAULT_ACTION", REFRESH).tx(refresh_tx()).accepts();
}

#[test]
fn refresh_accepts_changed_amounts_and_fee_asset() {
    // Output0 amount and asset are not constrained; output1 only needs to be a fee output.
    let tx = Tx {
        outputs: vec![
            Output { asset: [2; 32], amount: 12_345, script: vec![0x51] },
            Output { asset: [3; 32], amount: 5_000, script: vec![] },
        ],
        ..Default::default()
    };
    spend().witness("VAULT_ACTION", REFRESH).tx(tx).accepts();
}

#[test]
fn refresh_accepts_other_version_locktime_and_inputs() {
    let tx = Tx {
        version: 3,
        locktime: 9,
        inputs: vec![Input::default(), Input { txid: [7; 32], ..Default::default() }],
        ..refresh_tx()
    };
    spend().witness("VAULT_ACTION", REFRESH).tx(tx).accepts();
}

#[test]
fn refresh_rejects_wrong_number_of_outputs() {
    let three = Tx {
        outputs: vec![
            Output { script: vec![0x51], ..Default::default() },
            Output::fee(500),
            Output::fee(500),
        ],
        ..Default::default()
    };
    spend().witness("VAULT_ACTION", REFRESH).tx(three).rejects();

    let one = Tx { outputs: vec![Output { script: vec![0x51], ..Default::default() }], ..Default::default() };
    spend().witness("VAULT_ACTION", REFRESH).tx(one).rejects();

    let none = Tx { outputs: vec![], ..Default::default() };
    spend().witness("VAULT_ACTION", REFRESH).tx(none).rejects();
}

#[test]
fn refresh_rejects_changed_covenant_script() {
    // Output0 script 0x52 differs from the spent script 0x51.
    let tx = Tx { outputs: vec![Output::default(), Output::fee(1_000)], ..Default::default() };
    spend().witness("VAULT_ACTION", REFRESH).tx(tx).rejects();
}

#[test]
fn refresh_rejects_when_output1_is_not_a_fee() {
    // Non-empty script on output1: not a fee output.
    let tx = Tx {
        outputs: vec![
            Output { script: vec![0x51], ..Default::default() },
            Output { amount: 1_000, script: vec![0x52], ..Default::default() },
        ],
        ..Default::default()
    };
    spend().witness("VAULT_ACTION", REFRESH).tx(tx).rejects();
}

#[test]
fn refresh_rejects_wrong_or_invalid_signature() {
    spend().witness("VAULT_ACTION", "Right(Right(@SIG1))").tx(refresh_tx()).rejects();
    spend().witness("VAULT_ACTION", "Right(Right(@SIG2))").tx(refresh_tx()).rejects();
    spend().witness("VAULT_ACTION", "Right(Right(@INVALID))").tx(refresh_tx()).rejects();
}

#[test]
fn refresh_signature_covers_outputs() {
    let changed = Tx {
        outputs: vec![Output { script: vec![0x51], amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    spend()
        .witness("VAULT_ACTION", REFRESH)
        .signed_tx(refresh_tx())
        .tx(changed)
        .rejects();
}

#[test]
fn refresh_shape_is_enforced_only_on_refresh_branch() {
    // Cold branch is unconstrained by design, so any shape is accepted with key B; the refresh
    // branch rejects a non-refresh shape even with key C.
    spend().witness("VAULT_ACTION", COLD).tx(Tx::default()).accepts();
    let bad = Tx { outputs: vec![Output::default(), Output::fee(1_000)], ..Default::default() };
    spend().witness("VAULT_ACTION", REFRESH).tx(bad).rejects();
}
