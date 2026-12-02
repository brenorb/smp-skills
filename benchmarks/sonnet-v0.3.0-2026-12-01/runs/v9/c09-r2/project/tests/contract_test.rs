mod common;
use common::{Input, Output, Spend, Tx, pubkey};
use simplex_contract::artifacts::contract::ContractProgram;

const MIN: u32 = 25920;

fn source() -> &'static str {
    ContractProgram::SOURCE
}

fn inherit(sig: &str) -> String { format!("Left({sig})") }
fn cold(sig: &str) -> String { format!("Right(Left({sig}))") }
fn refresh(sig: &str) -> String { format!("Right(Right({sig}))") }

fn spend<'a>(action: &str) -> Spend<'a> {
    Spend::new(source()).witness("ACTION", action)
}

/// Transaction whose executing input has `sequence`, version `version`.
fn seq_tx(sequence: u32, version: u32) -> Tx {
    Tx { version, ..Tx::sequence(sequence) }
}

/// A valid refresh transaction: output0 re-locks to the current input's script (0x51), output1 is fee.
fn refresh_tx() -> Tx {
    Tx {
        outputs: vec![Output { script: vec![0x51], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    }
}

#[test]
fn sample_keys_match_test_secrets() {
    assert_eq!(pubkey(1), "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
    assert_eq!(pubkey(2), "0xc6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5");
    assert_eq!(pubkey(3), "0xf9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9");
}

// ---------------- Inheritance (A) ----------------

#[test]
fn inheritance_accepts_at_boundary_and_above() {
    spend(&inherit("@SIG1")).tx(seq_tx(MIN, 2)).accepts();
    spend(&inherit("@SIG1")).tx(seq_tx(MIN + 1, 2)).accepts();
    spend(&inherit("@SIG1")).tx(seq_tx(0xffff, 3)).accepts();
    // Other sequence bits (not 31/22) do not matter; only low16 counts.
    spend(&inherit("@SIG1")).tx(seq_tx((1 << 20) | MIN, 2)).accepts();
}

#[test]
fn inheritance_rejects_short_delay() {
    spend(&inherit("@SIG1")).tx(seq_tx(MIN - 1, 2)).rejects();
    spend(&inherit("@SIG1")).tx(seq_tx(0, 2)).rejects();
    // High bits above 16 do not add to the distance.
    spend(&inherit("@SIG1")).tx(seq_tx(0x0001_0000 | (MIN - 1), 2)).rejects();
}

#[test]
fn inheritance_rejects_version_below_2() {
    spend(&inherit("@SIG1")).tx(seq_tx(MIN, 1)).rejects();
    spend(&inherit("@SIG1")).tx(seq_tx(MIN, 0)).rejects();
}

#[test]
fn inheritance_rejects_disable_bit() {
    spend(&inherit("@SIG1")).tx(seq_tx((1 << 31) | MIN, 2)).rejects();
    spend(&inherit("@SIG1")).tx(seq_tx(0xffff_fffe, 2)).rejects();
    spend(&inherit("@SIG1")).tx(seq_tx(0xffff_ffff, 2)).rejects();
}

#[test]
fn inheritance_rejects_time_unit_bit() {
    spend(&inherit("@SIG1")).tx(seq_tx((1 << 22) | MIN, 2)).rejects();
    spend(&inherit("@SIG1")).tx(seq_tx((1 << 22) | 0xffff, 2)).rejects();
}

#[test]
fn inheritance_uses_current_input_not_aggregate() {
    // Another input carries a satisfying sequence; the executing input does not.
    let tx = Tx {
        inputs: vec![
            Input { sequence: 0xffff_fffe, ..Default::default() },
            Input { txid: [9; 32], sequence: MIN, ..Default::default() },
        ],
        index: 0,
        ..Default::default()
    };
    spend(&inherit("@SIG1")).tx(tx.clone()).rejects();
    // Executing the satisfying input accepts.
    spend(&inherit("@SIG1")).tx(Tx { index: 1, ..tx }).accepts();
}

#[test]
fn inheritance_requires_key_a() {
    spend(&inherit("@SIG2")).tx(seq_tx(MIN, 2)).rejects();
    spend(&inherit("@SIG3")).tx(seq_tx(MIN, 2)).rejects();
    spend(&inherit("@INVALID")).tx(seq_tx(MIN, 2)).rejects();
}

#[test]
fn inheritance_signature_covers_transaction() {
    let signed = seq_tx(MIN, 2);
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..seq_tx(MIN, 2)
    };
    spend(&inherit("@SIG1")).signed_tx(signed).tx(changed).rejects();
}

// ---------------- Cold (B) ----------------

#[test]
fn cold_accepts_without_other_constraints() {
    spend(&cold("@SIG2")).accepts();
    spend(&cold("@SIG2")).tx(seq_tx(0xffff_ffff, 1)).accepts();
    spend(&cold("@SIG2")).tx(seq_tx(0, 0)).accepts();
    let many = Tx {
        inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
        outputs: vec![
            Output::default(),
            Output { script: vec![0x53], amount: 500, ..Default::default() },
            Output::fee(500),
        ],
        ..Default::default()
    };
    spend(&cold("@SIG2")).tx(many).accepts();
}

#[test]
fn cold_requires_key_b() {
    spend(&cold("@SIG1")).rejects();
    spend(&cold("@SIG3")).rejects();
    spend(&cold("@INVALID")).rejects();
}

#[test]
fn cold_signature_covers_outputs() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    spend(&cold("@SIG2")).signed_tx(Tx::default()).tx(changed).rejects();
}

// ---------------- Refresh (C) ----------------

#[test]
fn refresh_accepts() {
    spend(&refresh("@SIG3")).tx(refresh_tx()).accepts();
}

#[test]
fn refresh_does_not_bind_asset_amount_or_fee() {
    // Different amount/asset on output0, large fee in another asset: still accepted.
    let tx = Tx {
        outputs: vec![
            Output { script: vec![0x51], asset: [2; 32], amount: 5, ..Default::default() },
            Output { asset: [3; 32], ..Output::fee(99_995) },
        ],
        ..Default::default()
    };
    spend(&refresh("@SIG3")).tx(tx).accepts();
    // Different current script, output0 matches it.
    let tx = Tx {
        inputs: vec![Input { script: vec![0x00, 0x14, 7, 7, 7], ..Default::default() }],
        outputs: vec![Output { script: vec![0x00, 0x14, 7, 7, 7], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    spend(&refresh("@SIG3")).tx(tx).accepts();
    // No timelock/version restriction on refresh.
    spend(&refresh("@SIG3")).tx(Tx { version: 1, ..refresh_tx() }).accepts();
}

#[test]
fn refresh_requires_key_c() {
    spend(&refresh("@SIG1")).tx(refresh_tx()).rejects();
    spend(&refresh("@SIG2")).tx(refresh_tx()).rejects();
    spend(&refresh("@INVALID")).tx(refresh_tx()).rejects();
}

#[test]
fn refresh_requires_same_script_on_output0() {
    let tx = Tx {
        outputs: vec![Output { script: vec![0x52], ..Default::default() }, Output::fee(1_000)],
        ..Default::default()
    };
    spend(&refresh("@SIG3")).tx(tx).rejects();
    // Script match is relative to the executing input, not to another input.
    let tx = Tx {
        inputs: vec![
            Input { script: vec![0x53], ..Default::default() },
            Input { txid: [9; 32], ..Default::default() },
        ],
        outputs: vec![Output { script: vec![0x51], ..Default::default() }, Output::fee(1_000)],
        index: 0,
        ..Default::default()
    };
    spend(&refresh("@SIG3")).tx(tx.clone()).rejects();
    spend(&refresh("@SIG3")).tx(Tx { index: 1, ..tx }).accepts();
}

#[test]
fn refresh_requires_exactly_two_outputs() {
    let one = Tx { outputs: vec![Output { script: vec![0x51], ..Default::default() }], ..Default::default() };
    spend(&refresh("@SIG3")).tx(one).rejects();
    let three = Tx {
        outputs: vec![
            Output { script: vec![0x51], ..Default::default() },
            Output::fee(500),
            Output::fee(500),
        ],
        ..Default::default()
    };
    spend(&refresh("@SIG3")).tx(three).rejects();
}

#[test]
fn refresh_requires_fee_output1() {
    let tx = Tx {
        outputs: vec![
            Output { script: vec![0x51], ..Default::default() },
            Output { script: vec![0x52], amount: 1_000, ..Default::default() },
        ],
        ..Default::default()
    };
    spend(&refresh("@SIG3")).tx(tx).rejects();
    // Fee first, covenant second: wrong order.
    let tx = Tx {
        outputs: vec![Output::fee(1_000), Output { script: vec![0x51], ..Default::default() }],
        ..Default::default()
    };
    spend(&refresh("@SIG3")).tx(tx).rejects();
}

#[test]
fn refresh_rejects_confidential_fee_output() {
    use simplex::simplicityhl::elements::confidential;
    let tx = Tx {
        edit: Some(|tx, _| {
            // Make output1's value confidential (a valid commitment point) while keeping empty script.
            let bytes: [u8; 33] = [
                0x08, 0x79, 0xbe, 0x66, 0x7e, 0xf9, 0xdc, 0xbb, 0xac, 0x55, 0xa0, 0x62, 0x95, 0xce,
                0x87, 0x0b, 0x07, 0x02, 0x9b, 0xfc, 0xdb, 0x2d, 0xce, 0x28, 0xd9, 0x59, 0xf2, 0x81,
                0x5b, 0x16, 0xf8, 0x17, 0x98,
            ];
            tx.output[1].value = confidential::Value::from_commitment(&bytes).unwrap();
        }),
        ..refresh_tx()
    };
    spend(&refresh("@SIG3")).tx(tx).rejects();
}

#[test]
fn malformed_witness_is_not_accepted() {
    // Wrong signature for the selected branch is a program rejection.
    spend(&cold("@SIG3")).tx(refresh_tx()).rejects();
    spend(&refresh("@SIG2")).tx(refresh_tx()).rejects();
}
