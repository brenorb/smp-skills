The contract is built and all 8 offline execution tests pass. The project is at `contract/` inside the workspace.

**Interface**
- Program: `contract/simf/contract.simf`
- Deployment parameter: `param::TARGET_HASH: u256`, the 32-byte SHA-256 target. It is fixed at instantiation and is not supplied by the spender.
- Spend witness: `witness::PREIMAGE: u256`, which is exactly 32 bytes.
- Logic: `assert!(jet::eq_256(sha256_32(PREIMAGE), TARGET_HASH))`. There are no signature, locktime, output, or fee constraints.

**Validation**
- `simplex init contract` created the project. I replaced the sample P2PK program and dummy test, and set `Simplex.toml` to the `simf/` → `src/artifacts/` layout.
- `simplex build` exited 0. `metadata.json` lists `contract.simf`, and `src/artifacts/contract.rs` was generated.
- `simplex test --no-simplex --show-output` ran 8 tests, all passing:
  - Accepts the correct preimage.
  - Accepts the correct preimage under varied locktime, sequence, version, extra input, and mutated output. This confirms there are no transaction constraints.
  - Rejects, at the execution stage: a different 32-byte preimage, an all-zero preimage, and a correct preimage against a different target.
  - Rejects a missing witness at the satisfaction stage.
  - Rejects a 31-byte witness at the witness-parsing stage.
  - Checks that the fixture's hashes are distinct.
- The fixture is the skill's `contract_test_fixture.rs`, copied unchanged to `tests/common/mod.rs`. The positive tests use fixture key 1's 32-byte x-only key as the preimage, and its SHA-256 as the target.

**Limitations**
- No real target hash was supplied, so the tests use a fixture-derived one. A production deployment must instantiate `TARGET_HASH` with its own value. The default-argument CMR in the metadata is not the deployed CMR.
- I did not run `cargo check --offline` separately. The `simplex test` run compiled the generated bindings, so that check is covered only indirectly.
- Tests run in the offline fixture environment, not on a regtest chain or through consensus.
- The program does not restrict who can spend. Anyone who learns the preimage can spend, and that is the intended behaviour of this challenge.