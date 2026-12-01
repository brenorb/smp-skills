The contract is built and all 11 offline execution tests pass.

**Interface**
- Source: `contract/simf/contract.simf`
- Deployment parameter: `param::EXPECTED_HASH: u256`, the SHA-256 digest to match. No hash literal was supplied, so it must be set at instantiation.
- Spender witness: `witness::PREIMAGE: u256`, which is exactly 32 raw bytes.
- Logic: SHA-256 of the 32 bytes via `jet::sha_256_ctx_8_*`, then `assert!(jet::eq_256(digest, EXPECTED_HASH))`. There are no signature, locktime, output or fee constraints.

**Validation**
- `simplex build` exited 0. `src/artifacts/metadata.json` lists `contract.simf` and `contract.rs` was generated.
- `simplex test --no-simplex --show-output`: 11 passed, 0 failed. The tests are in `tests/contract.rs`, using the copied fixture in `tests/common/mod.rs`.
  - Accepts: a matching preimage (two distinct ones), and a matching preimage under varied locktime, sequence, version, an extra input and an altered output.
  - Rejects in execution: a one-bit-flipped preimage, a preimage for a different hash, a witness equal to the expected hash, and an all-zero witness.
  - Rejects with the expected stage: 31-byte and 33-byte witnesses (`witness-parsing`), missing witness (`satisfaction`), missing parameter (`arguments`).
- The scaffolded `p2pk.simf` and dummy test were removed.

**Limitations**
- I did not run `cargo check --offline`, because the session allows only the Simplex CLI. The test build compiles the generated bindings, but that is not the same check.
- The positive tests use preimages the test chooses (`0x11…`, `0..31`), so their expected hashes are known to the tests. A deployed challenge has no such preimage.
- Tests run only in the offline fixture environment. They do not test on-chain inclusion or a regtest node.
- The `metadata.json` CMR is for the default, uninstantiated program. It is not the deployed CMR, which depends on the actual `EXPECTED_HASH` argument.