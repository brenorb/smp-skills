# Testing

Two kinds of tests: offline execution with the bundled fixture (below), and [funding and spending on regtest](#fund-and-spend-on-regtest) with `#[simplex::test]`. Use regtest when the environment allows it and the task asks for a real spend; use the fixture for exhaustive acceptance and rejection cases.

## Offline execution tests

Simplex can run ordinary Rust tests with `simplex test --no-simplex --show-output`. This launches its bundled nextest runner and compiles the real generated bindings. It does not start a regtest node for ordinary `#[test]` functions. `#[simplex::test]` functions instead receive a network `TestContext` and normally start Elements/Electrs; use those when testing actual blockchain inclusion or SDK broadcasting.

Copy [the fixture](../assets/contract_test_fixture.rs) unchanged to `tests/common/mod.rs` and add `hex = "0.4"` to `[dev-dependencies]` (with the Cargo CLI: `cargo add --dev hex@0.4`). It builds a real Elements transaction environment, instantiates your source, signs with deterministic test keys, and executes the program. It contains no policy; everything you need to know about it is below, so there is no need to read it. Dependencies must be pre-provisioned for offline Cargo. Write your cases in `tests/contract.rs`:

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

- `param` and `witness` take SimplicityHL literals, parsed with the types the source declares: `"Left((@SIG1, 0x00))"`, `"[Some(@SIG1), None]"`, `"1000"`. Inside them `@PK1`..`@PK8` are x-only keys of the test secrets 1 to 8, `@SIGn` signs `sig_all_hash`, `@MSGn` signs your own digest (below), and `@INVALID` is 64 zero bytes. Setting a name twice replaces it, so a case can override the base.
- `accepts()` and `rejects()` assert the outcome. `rejects()` fails unless the **program** rejected: a typo in a witness, parameter or source is reported as such and never passes as a rejection. Use `run()` for the `Failure { stage, message }` itself (`compilation`, `arguments`, `witness`, `satisfaction`, `execution`), for example to check that a missing witness stops at `satisfaction`.
- `Tx` holds `version`, `locktime`, `inputs`, `outputs`, `index` (the executing input), `genesis` and `internal_key`. `Input` holds `txid`, `vout`, `sequence`, `asset`, `amount`, `script`, `script_sig`, `annex` and `issuance`; `Output` holds `asset`, `amount` and `script`, and an empty script is a fee. Defaults: one input spending 100000 of asset `[1; 32]` with script `51`; a 99000 output with script `52` and a 1000 fee. For confidential values, nonces, proofs or reissuance, set `edit` to a function on the raw `Transaction` and UTXOs.
- `tx(...)` is what executes. `signed_tx(...)` is what the signatures commit to, if different. Together they test exactly which fields a signature covers: sign the base, execute a variant, and expect acceptance if the field is uncommitted or rejection if it is committed. Do this once per field of the specification.
- Compile errors show line and column.

The `edit` hook, for confidential values and proofs. Commitments and proofs only need the right format here, they are not verified. The environment hashes a surjection proof only if that output's asset is confidential, and a range proof only if its value is, so make the output confidential in **both** transactions to test the proof alone:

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

- `common::pubkey(n)` and `common::pubkey_hash(n)` give the literals of test key n. Before using a supplied hash or key literal in a test, compare it with these; secret 1 is the generator point `0x79be667e...`. If no test key matches a fixed literal, say so, and test the positive path by replacing only that literal in a copy of the source (`SOURCE.replace(...)`).

### Custom digests and commitments

When the contract verifies its own digest, the test must compute that digest **independently**, from native jets, not by reusing the contract's code. `Env` runs any jet in the signed transaction's environment:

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

`env.jet(name)` is for jets that return an integer (big-endian bytes at the jet's width), `env.jet_option(name)` for `Option` results, `env.jet_at(name, i)` for indexed jets. An external message such as an oracle report needs no environment: `.message(|_| sha256(&report_bytes))`. For a commitment compared with a fixed literal, print the value your digest function computes for a chosen transaction and substitute it for the literal in a copy of the source.

Never finish with the positive path `#[ignore]`d or untested: if it cannot run, the contract is unverified.

### What to cover

At least one accepted spend per authorized path, with the requirements at their exact boundary, and one rejection per requirement. For optional multisig, every signature-presence subset and an invalid extra signature. For a lock: below, at and above the limit, final and disabled sequences, the wrong unit, an old transaction version, and another input's delay. Include acceptance when things the request does **not** restrict change (other outputs, amounts, versions, extra inputs): an unrequested restriction is a bug too. Execution tests inspect transaction fields; they do not establish that a node includes a transaction at a particular height.

Remove the initializer's `todo!()` dummy test. A suite that only compares strings or a reimplementation of the policy does not test the contract.

## Fund and spend on regtest

`simplex test` starts a local Elements and Electrs regtest, funds a default signer, and runs every `#[simplex::test]` function on it. It needs no configuration and no network beyond localhost. Add `anyhow` first: `cargo add anyhow@1`. This is a complete `tests/p2pk_test.rs` for the `simf/p2pk.simf` that `simplex init p2pk` creates (parameter `PUBLIC_KEY`, witness `SIGNATURE`):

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

Run `simplex build`, then `simplex test --show-output`. Both tests must be listed as `PASS`.

- The crate is `simplex_NAME` for a project made with `simplex init NAME`. For another contract, read the generated `src/artifacts/CONTRACT.rs` for its program, argument and witness structs: `simf/vault.simf` gives `VaultProgram` in `artifacts::vault` and `VaultArguments`/`VaultWitness` in `artifacts::vault::derived_vault`. A witness struct must be complete; `default()` fills placeholders the signer then replaces.
- `ProgramSignature::new("SIGNATURE")` names the witness field without the `witness::` prefix and signs `sig_all_hash`. For a signature inside an `Either`, tuple or array, supply a witness that takes that branch and add `.at_path(["Left", "0"])`. For a digest derived from `sig_all_hash`, add `.with_message(...)`. Pass `None::<ProgramSignature>` to use the witness exactly as supplied.
- `signer.estimate(&tx)` reports the fee without broadcasting.
- A rejected program fails locally in `broadcast`, before the node sees the transaction. Assert the failure comes from executing the program: an unfunded script or malformed witness also errors, and proves nothing about the policy.
