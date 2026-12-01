The contract is built and all 12 offline tests pass.

**Interface**

- Program: `contract/simf/contract.simf`
- Deployment parameter: `PUBLIC_KEY: Pubkey` (x-only key). The benchmark instance uses A = `79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798`.
- Spend witness: `SIGNATURE: Signature` (64-byte BIP340 signature).
- Logic: `jet::bip_0340_verify((PUBLIC_KEY, jet::sig_all_hash()), SIGNATURE)`. It accepts exactly when that verification succeeds. There is no other branch.

**Validation**

- `simplex build` exited 0. `src/artifacts/metadata.json` lists `contract.simf` with its CMR, and the binding was generated.
- `simplex test --no-simplex --show-output` ran 12 tests, all passed:
  - Accepted: a signature by key A over the native digest; a different locktime, sequence and version; an extra unrelated input; key B with a B signature (confirms the parameter is used).
  - Rejected at execution: a signature by another key; key A's signature with parameter B; an all-zero signature; a changed output after signing.
  - Rejected at the expected interface stage: missing signature (`satisfaction`); malformed signature hex (`witness-parsing`); missing `PUBLIC_KEY` (`arguments`).
- The positive A test passes only if fixture secret 1's x-only key equals A. So the fixture's `@PK1` is confirmed to be A.
- `tests/diagnose.rs` is a source-diagnostic test that also passed.

**Choices I made**

- Removed the sample `p2pk.simf` and `p2pk_test.rs` so the project holds only this contract.
- Added `hex = "0.4"` to `[dev-dependencies]` for the fixture, and copied the fixture unchanged to `tests/common/mod.rs`.
- Tests are in `tests/contract.rs`.

**Limitations**

- `cargo check --offline` was not run, because direct Cargo is prohibited here. `simplex test` compiled the crate and bindings, so the generated code did build.
- Tests run in the offline fixture's synthetic Elements environment, not a funded chain transaction. They do not test node inclusion, broadcast, or consensus.
- The metadata CMR uses default arguments. The deployed CMR for key A comes from instantiating with that argument, which the tests do but no deployment artifact records.
- The contract has no timelock, output, or fee checks, as the request specifies.