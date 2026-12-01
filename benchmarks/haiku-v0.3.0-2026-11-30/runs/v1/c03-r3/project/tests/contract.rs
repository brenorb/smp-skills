mod common;

use common::{evaluate, Failure, Tx};
use simplex::simplicityhl::simplicity::bitcoin::secp256k1;

const SOURCE: &str = include_str!("../simf/contract.simf");

// Fixed keys from the specification.
const KEY_A: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const KEY_B: &str = "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";
const KEY_C: &str = "f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9";

/// Run the contract with witness slots A, B, C in that order.
fn run(slots: [&str; 3], tx: Tx) -> Result<(), Failure> {
    let witness = [("SIG_A", slots[0]), ("SIG_B", slots[1]), ("SIG_C", slots[2])];
    evaluate(SOURCE, &[], &witness, tx)
}

fn accept(slots: [&str; 3]) {
    if let Err(e) = run(slots, Tx::default()) {
        panic!("expected acceptance for {slots:?}, got {e:?}");
    }
}

fn reject(slots: [&str; 3]) {
    let e = run(slots, Tx::default()).expect_err(&format!("expected rejection for {slots:?}"));
    assert_eq!(e.stage, "execution", "unexpected failure stage for {slots:?}: {e:?}");
}

#[test]
fn fixture_secret_keys_are_the_fixed_keys() {
    // The fixture signs with secrets 1, 2, 3 for slots A, B, C. The valid-path tests
    // only mean something if those secrets derive the fixed keys A, B, C.
    let secp = secp256k1::Secp256k1::new();
    for (n, expected) in [(1u8, KEY_A), (2, KEY_B), (3, KEY_C)] {
        let mut bytes = [0u8; 32];
        bytes[31] = n;
        let secret = secp256k1::SecretKey::from_slice(&bytes).unwrap();
        let kp = secp256k1::Keypair::from_secret_key(&secp, &secret);
        assert_eq!(hex::encode(kp.x_only_public_key().0.serialize()), expected);
    }
}

#[test]
fn two_valid_signatures_accept_for_every_pair() {
    accept(["Some(@SIG1)", "Some(@SIG2)", "None"]);
    accept(["Some(@SIG1)", "None", "Some(@SIG3)"]);
    accept(["None", "Some(@SIG2)", "Some(@SIG3)"]);
}

#[test]
fn every_presence_pattern_accepts_only_exactly_two_valid() {
    // Enumerate all 8 presence subsets; every present slot carries its valid signature.
    for mask in 0u8..8 {
        let slots: Vec<String> = (0..3)
            .map(|i| {
                if mask >> i & 1 == 1 {
                    format!("Some(@SIG{})", i + 1)
                } else {
                    "None".to_string()
                }
            })
            .collect();
        let refs = [slots[0].as_str(), slots[1].as_str(), slots[2].as_str()];
        if mask.count_ones() == 2 {
            accept(refs);
        } else {
            reject(refs);
        }
    }
}

#[test]
fn zero_signatures_reject() {
    reject(["None", "None", "None"]);
}

#[test]
fn one_signature_rejects_in_each_slot() {
    reject(["Some(@SIG1)", "None", "None"]);
    reject(["None", "Some(@SIG2)", "None"]);
    reject(["None", "None", "Some(@SIG3)"]);
}

#[test]
fn three_valid_signatures_reject() {
    reject(["Some(@SIG1)", "Some(@SIG2)", "Some(@SIG3)"]);
}

#[test]
fn two_valid_plus_invalid_third_rejects() {
    reject(["Some(@SIG1)", "Some(@SIG2)", "Some(@INVALID)"]);
}

#[test]
fn invalid_signature_in_any_present_slot_rejects() {
    reject(["Some(@INVALID)", "Some(@SIG2)", "None"]);
    reject(["Some(@SIG1)", "Some(@INVALID)", "None"]);
    reject(["Some(@INVALID)", "None", "Some(@SIG3)"]);
    reject(["None", "Some(@INVALID)", "Some(@SIG3)"]);
}

#[test]
fn invalid_signature_alone_rejects() {
    reject(["Some(@INVALID)", "None", "None"]);
}

#[test]
fn signature_from_wrong_key_rejects() {
    // A valid Schnorr signature by key B placed in slot A (and vice versa) must fail.
    reject(["Some(@SIG2)", "Some(@SIG2)", "None"]);
    reject(["Some(@SIG1)", "Some(@SIG1)", "None"]);
    reject(["Some(@SIG1)", "None", "Some(@SIG1)"]);
}

#[test]
fn two_valid_signatures_reject_when_transaction_altered_after_signing() {
    let tx = Tx {
        mutate_output_after_signing: true,
        ..Tx::default()
    };
    let slots = ["Some(@SIG1)", "Some(@SIG2)", "None"];
    let witness = [("SIG_A", slots[0]), ("SIG_B", slots[1]), ("SIG_C", slots[2])];
    let e = evaluate(SOURCE, &[], &witness, tx).expect_err("altered transaction must reject");
    assert_eq!(e.stage, "execution", "unexpected failure stage: {e:?}");
}

#[test]
fn accepts_regardless_of_timelock_fields() {
    // The policy has no time condition: transaction lock/sequence/version are not checked.
    let variants = [
        Tx { locktime: 0, sequence: 0xffff_ffff, ..Tx::default() },
        Tx { locktime: 800_000, ..Tx::default() },
        Tx { locktime: 1_700_000_000, ..Tx::default() },
        Tx { version: 1, ..Tx::default() },
    ];
    for tx in variants {
        let witness = [("SIG_A", "Some(@SIG1)"), ("SIG_B", "Some(@SIG2)"), ("SIG_C", "None")];
        if let Err(e) = evaluate(SOURCE, &[], &witness, tx) {
            panic!("expected acceptance for {tx:?}, got {e:?}");
        }
    }
}

#[test]
fn missing_witness_slot_rejects_at_satisfaction() {
    let witness = [("SIG_B", "Some(@SIG2)"), ("SIG_C", "None")];
    let e = evaluate(SOURCE, &[], &witness, Tx::default())
        .expect_err("missing witness must reject");
    assert_eq!(e.stage, "satisfaction", "unexpected failure stage: {e:?}");
}
