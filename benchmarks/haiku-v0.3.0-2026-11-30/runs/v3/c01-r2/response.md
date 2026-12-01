The contract is built and all 14 offline execution tests pass.

**Interface** (project at `contract/`, source at `contract/simf/contract.simf`)
- Deployment parameter `param::PUBLIC_KEY: Pubkey` (x-only key). The benchmark instance uses key A, `0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798`.
- Spender witness `witness::SIGNATURE: Signature` (64-byte BIP340 signature).
- Single path: `jet::bip_0340_verify((PUBLIC_KEY, jet::sig_all_hash()), SIGNATURE)`. It accepts exactly when that verification succeeds. No other path, and no locktime, output, asset or count checks.

**Validation**
- `simplex build` succeeded. `src/artifacts/metadata.json` lists `contract.simf`, and the generated `contract.rs` binding is present. The CMR in metadata (`205f0608…`) is for default arguments, not the key-A instance.
- `simplex test --no-simplex --show-output`: 14 passed, 0 failed. The fixture ran the real program against real transactions and signatures.
  - Acceptance: key A signature accepts; it also accepts across different locktime and sequence values, output shapes, version 1 and a three-input transaction with the index on input 1. A custom message equal to `sig_all_hash` (taken from `env.jet`) accepts. Key B as the parameter accepts a key-B signature.
  - Rejection: another key's signatures (`@SIG2`, `@SIG3`) are rejected; an invalid signature is rejected; a key-A parameter rejects a key-B signature; a signature over an unrelated message is rejected; changing the outputs, inputs, version or locktime after signing is rejected; a missing witness fails at the `satisfaction` stage.

**Changes made**
- Replaced the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs` (the `todo!()` dummy) with the contract and tests.
- Copied the fixture unchanged to `tests/common/mod.rs`.
- Added `hex = "0.4"` under `[dev-dependencies]` in `Cargo.toml`, which the fixture requires.
- Did not touch `skill/` or `toolbox/`.

**Limitations**
- Execution tests only. I did not run a regtest spend, and I did not compute or publish the key-A deployment CMR or address.
- The contract cannot inspect chain height or UTXO age; the request does not need that.
- Signatures in the tests come from deterministic test keys, not the key-A secret, which is not in the project. The fixture uses test secret 1, whose x-only key equals A.