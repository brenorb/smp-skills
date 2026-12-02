# Testing

Copy `assets/contract_test_fixture.rs` unchanged to `tests/common/mod.rs` and add `hex = "0.4"` to `[dev-dependencies]`. It runs your program in a real transaction environment with real signatures and contains no policy. This is its whole interface, so there is nothing to look up in the file:

```text
Spend::new(source: &str) -> Spend            source may use crate:: modules and installed dependencies
  .param(name, literal) .witness(name, literal)      setting a name again replaces it
  .tx(Tx)                                    the transaction that executes (default: Tx::default())
  .signed_tx(Tx)                             the one signatures commit to, if different
  .message(|env: &Env| -> [u8; 32])          what @MSGn signs
  .accepts() .rejects()                      assert the outcome
  .run() -> Result<(), Failure { stage, message }>   compilation, arguments, witness, satisfaction, execution
Tx { version: u32 = 2, locktime: u32 = 0, inputs, outputs, index: usize = 0, genesis: [u8; 32], internal_key: &str, edit }
  Tx::sequence(n)  Tx::locktime(n)           one input, the rest default
Input { txid: [u8; 32], vout: u32, sequence: u32 = 0xfffffffe, asset: [u8; 32] = [1; 32], amount: u64 = 100_000, script: Vec<u8> = [0x51], script_sig: Vec<u8>, annex: Option<Vec<u8>>, issuance: Option<u64> }
Output { asset: [u8; 32] = [1; 32], amount: u64 = 99_000, script: Vec<u8> = [0x52] }   Output::fee(amount)    default outputs: one payment, fee 1_000
Env: jet(name) -> Vec<u8>   jet_option(name) -> Option<Vec<u8>>   jet_at(name, i: u32) -> Option<Vec<u8>>
sha256(&[u8]) -> [u8; 32]   pubkey(n: usize) -> String   pubkey_hash(n: usize) -> String
```

In literals, `@PK1`..`@PK8` are the x-only keys of test secrets 1 to 8, `@SIGn` signs `sig_all_hash`, `@MSGn` signs your digest, `@INVALID` is 64 zero bytes. They work inside `Some(...)`, `Left((..., ...))` and arrays. Secret 1 is the generator point `0x79be667e...`; compare a given key or hash with `pubkey(n)` or `pubkey_hash(n)` before assuming anything about it.

```rust
mod common;
use common::{Input, Output, Spend, Tx};

const SOURCE: &str = include_str!("../simf/contract.simf");

fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).param("OWNER", "@PK1").witness("AUTH", "@SIG1")
}

#[test]
fn owner_spends() {
    spend().accepts();
    spend().tx(Tx { locktime: 5, ..Tx::sequence(0) }).accepts();
}

#[test]
fn others_cannot_spend() {
    spend().witness("AUTH", "@SIG2").rejects();
    spend().witness("AUTH", "@INVALID").rejects();
}

#[test]
fn signature_covers_the_outputs() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..Default::default()
    };
    spend().signed_tx(Tx::default()).tx(changed).rejects();
}

#[test]
fn signature_covers_every_input() {
    let more = Tx { inputs: vec![Input::default(), Input { txid: [9; 32], ..Default::default() }], ..Default::default() };
    spend().signed_tx(Tx::default()).tx(more.clone()).rejects();
    spend().tx(more).accepts();
}
```

- `rejects()` passes only if the **program** rejected. A typo, a missing witness or a compile error is reported as such.
- To test what a signature covers, sign one transaction and execute a variant with `signed_tx`, once per field. Expect acceptance for a field the request leaves uncommitted.
- For a fixed literal you cannot satisfy (a hash, someone's key), replace only that literal in a copy of the source: `SOURCE.replace(...)`. With modules, use `ContractProgram::SOURCE`, the flattened source.
- Test helpers alone: `Spend::new("use crate::lib::math::f; fn main() { ... }")`.

Cover each authorized path at its exact boundary, one rejection per requirement, and acceptance when something the request does not restrict changes. Never leave an acceptance test ignored: without it the contract is unverified.

## Custom digests

Compute the expected digest independently, from native jets, not with the contract's code:

```rust
use common::{Env, sha256};

fn digest(env: &Env) -> [u8; 32] {
    let mut bytes = env.jet("inputs_hash");
    bytes.extend(env.jet("current_index"));
    match env.jet_option("current_annex_hash") {
        None => bytes.push(0),
        Some(hash) => { bytes.push(1); bytes.extend(hash) }
    }
    bytes.extend(env.jet_at("output_hash", 0).unwrap());
    sha256(&bytes)
}

#[test]
fn custom_signature() {
    Spend::new(SOURCE).witness("SIG", "@MSG1").message(digest).accepts();
}
```

An oracle message needs no environment: `.message(|_| sha256(&report))`.

## Confidential values and proofs

Commitments and proofs only need the right format here. A proof counts only if that output's asset (surjection) or value (range) is confidential, so make it confidential in both transactions to test the proof alone.

```rust
use simplex::simplicityhl::elements::{SurjectionProof, Transaction, confidential};
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

fn confidential_output(tx: &mut Transaction, _utxos: &mut Vec<ElementsUtxo>) {
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let point = |prefix: &str| hex::decode(format!("{prefix}{x}")).unwrap();
    tx.output[0].asset = confidential::Asset::from_commitment(&point("0a")).unwrap();
    tx.output[0].value = confidential::Value::from_commitment(&point("08")).unwrap();
    tx.output[0].nonce = confidential::Nonce::from_commitment(&point("02")).unwrap();
    let proof = [vec![1, 0, 1], vec![0x11; 64]].concat();
    tx.output[0].witness.surjection_proof = SurjectionProof::from_slice(&proof).unwrap();
}

#[test]
fn signature_covers_confidential_output_data() {
    let changed = Tx { edit: Some(confidential_output), ..Default::default() };
    spend().signed_tx(Tx::default()).tx(changed.clone()).rejects();
    spend().tx(changed).accepts();
}
```

## Fund and spend on regtest

`simplex test` without flags starts a local Elements and Electrs, funds a default signer, and runs every `#[simplex::test]`. Add `anyhow = "1"` to `[dependencies]`. A complete `tests/p2pk_test.rs` for the `simf/p2pk.simf` of `simplex init p2pk`:

```rust
use simplex::transaction::{FinalTransaction, PartialInput, ProgramInput, ProgramSignature};
use simplex_p2pk::artifacts::p2pk::P2pkProgram;
use simplex_p2pk::artifacts::p2pk::derived_p2pk::{P2pkArguments, P2pkWitness};

/// Funds the program locked to `public_key`, then tries to spend it as the default signer.
fn fund_and_spend(context: &simplex::TestContext, public_key: [u8; 32]) -> anyhow::Result<()> {
    let signer = context.get_default_signer();
    let provider = context.get_default_provider();
    let program = P2pkProgram::new(P2pkArguments { public_key });
    let script = program.get_script_pubkey(context.get_network());

    // Fund: pay the program's address and wait for confirmation.
    signer.send(script.clone(), 10_000)?.wait()?;
    let utxos = provider.fetch_scripthash_utxos(&script)?;
    assert_eq!(utxos.len(), 1);

    // Spend: the signer fills witness::SIGNATURE. The remaining value returns to the signer.
    let mut tx = FinalTransaction::new();
    tx.add_program_input(
        PartialInput::new(utxos[0].clone()),
        ProgramInput::new(Box::new(program.as_ref().clone()), P2pkWitness::default()),
        Some(ProgramSignature::new("SIGNATURE")),
    );
    signer.broadcast(&tx)?.wait()?;
    assert!(provider.fetch_scripthash_utxos(&script)?.is_empty());
    Ok(())
}

#[simplex::test]
fn owner_spends(context: simplex::TestContext) -> anyhow::Result<()> {
    let owner = context.get_default_signer().get_schnorr_public_key().serialize();
    fund_and_spend(&context, owner)
}

#[simplex::test]
fn other_key_cannot_spend(context: simplex::TestContext) -> anyhow::Result<()> {
    let other = context.random_signer().get_schnorr_public_key().serialize();
    let error = fund_and_spend(&context, other).expect_err("spend with the wrong key must fail");
    assert!(format!("{error:?}").contains("did not execute"), "unexpected failure: {error:?}");
    Ok(())
}
```

- `ProgramSignature::new("SIGNATURE")` names a witness and signs `sig_all_hash`. Inside an `Either`, tuple or array, supply a witness that takes that branch and add `.at_path(["Left", "0"])`. For another digest add `.with_message(...)`. `None::<ProgramSignature>` uses the witness as supplied.
- `signer.estimate(&tx)` gives the fee without broadcasting.
- A rejected program fails locally in `broadcast`. Assert on `did not execute`: an unfunded script or malformed witness also errors, and proves nothing.
