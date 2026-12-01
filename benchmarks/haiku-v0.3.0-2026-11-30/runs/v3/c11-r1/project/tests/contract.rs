mod common;
use common::{Input, Spend, Tx, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

/// Lowercase 0x-prefixed SimplicityHL u256 literal for 32 raw bytes.
fn lit(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(bytes))
}

/// Challenge parameter for a preimage: SHA-256 of its raw 32 bytes, computed by the fixture.
fn challenge_of(preimage: &[u8; 32]) -> String {
    lit(&sha256(preimage))
}

/// Spend with the given deployment challenge and spender witness.
fn spend(challenge: &str, witness: &str) -> Spend<'static> {
    Spend::new(SOURCE).param("CHALLENGE", challenge).witness("PREIMAGE", witness)
}

fn sample_preimages() -> Vec<[u8; 32]> {
    let mut counting = [0u8; 32];
    for (i, b) in counting.iter_mut().enumerate() {
        *b = i as u8;
    }
    vec![[0u8; 32], [0xff; 32], counting, [0x42; 32]]
}

#[test]
fn accepts_preimage_of_challenge() {
    for p in sample_preimages() {
        spend(&challenge_of(&p), &lit(&p)).accepts();
    }
}

#[test]
fn accepts_known_sha256_vector() {
    // SHA-256 of 32 zero bytes (independent of the contract; the fixture computes it).
    let zeros = [0u8; 32];
    assert_eq!(
        hex::encode(sha256(&zeros)),
        "66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925"
    );
    spend(
        "0x66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925",
        &lit(&zeros),
    )
    .accepts();
}

#[test]
fn rejects_wrong_preimage() {
    let p = [0x42u8; 32];
    let challenge = challenge_of(&p);
    // Different witnesses, including a single-bit flip of the true preimage.
    let mut flipped = p;
    flipped[31] ^= 1;
    for wrong in [[0u8; 32], [0x43; 32], flipped] {
        spend(&challenge, &lit(&wrong)).rejects();
    }
}

#[test]
fn rejects_byte_reversed_preimage() {
    // The raw 32 bytes are hashed as given; a reversed encoding of the preimage must fail.
    let mut p = [0u8; 32];
    for (i, b) in p.iter_mut().enumerate() {
        *b = i as u8;
    }
    let mut reversed = p;
    reversed.reverse();
    spend(&challenge_of(&p), &lit(&reversed)).rejects();
}

#[test]
fn rejects_challenge_itself_as_witness() {
    // Hashing the challenge does not reproduce it, so it cannot be used as its own preimage.
    let p = [0x07u8; 32];
    let challenge = sha256(&p);
    spend(&lit(&challenge), &lit(&challenge)).rejects();
}

#[test]
fn rejects_preimage_of_a_different_challenge() {
    let p = [0x01u8; 32];
    let q = [0x02u8; 32];
    spend(&challenge_of(&q), &lit(&p)).rejects();
}

#[test]
fn rejects_missing_witness_at_satisfaction() {
    let p = [0x03u8; 32];
    let failure = Spend::new(SOURCE)
        .param("CHALLENGE", &challenge_of(&p))
        .run()
        .expect_err("a spend without PREIMAGE must fail");
    assert_eq!(failure.stage, "satisfaction", "unexpected failure: {failure:?}");
}

#[test]
fn rejects_wrong_length_witness() {
    let p = [0x03u8; 32];
    let challenge = challenge_of(&p);
    // 31 and 33 bytes are not u256 values; the program must not run on them.
    let short = format!("0x{}", hex::encode(&p[..31]));
    let long = format!("0x{}{}", hex::encode(p), "00");
    for bad in [short, long] {
        let failure = spend(&challenge, &bad)
            .run()
            .expect_err("a non-32-byte witness must fail");
        assert_ne!(failure.stage, "execution", "wrong length reached execution: {failure:?}");
    }
}

#[test]
fn accepts_regardless_of_transaction_fields() {
    let p = [0x99u8; 32];
    let challenge = challenge_of(&p);
    let w = lit(&p);
    // Nothing about the spending transaction is constrained.
    spend(&challenge, &w).tx(Tx::locktime(500_000_123)).accepts();
    spend(&challenge, &w).tx(Tx::sequence(0)).accepts();
    spend(&challenge, &w).tx(Tx { version: 1, ..Default::default() }).accepts();
    spend(&challenge, &w)
        .tx(Tx {
            inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }],
            index: 1,
            ..Default::default()
        })
        .accepts();
    spend(&challenge, &w).tx(Tx { outputs: vec![], ..Default::default() }).accepts();
}

#[test]
fn accepts_without_any_signature_when_signed_tx_differs() {
    let p = [0x5au8; 32];
    // Changing the committed transaction changes nothing: there is no signature to bind it.
    spend(&challenge_of(&p), &lit(&p))
        .signed_tx(Tx::default())
        .tx(Tx::locktime(77))
        .accepts();
}
