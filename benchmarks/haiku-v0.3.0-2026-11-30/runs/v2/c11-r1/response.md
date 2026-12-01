The preimage challenge is built and its execution tests pass (13/13 after one rename). The contract is in `contract/simf/contract.simf`, in a project created with `simplex init contract`.

**Interface**
- Deployment parameter: `TARGET_HASH: u256`, the 32-byte SHA-256 digest to match. The request gives no literal, so it is a parameter. Supply it as `0x` plus 64 hex digits.
- Spender witness: `PREIMAGE: u256`, exactly 32 bytes. Supply it as `0x` plus 64 hex digits.
- Predicate: accept iff `SHA-256(raw 32 bytes of PREIMAGE) == TARGET_HASH`, computed with the native `sha_256_ctx_8_*` jets and compared with `eq_256`.
- No signature, output, input, locktime or sequence constraint.

**Validation**
- `simplex build` exited 0. `src/artifacts/metadata.json` lists `contract.simf`, and the binding `src/artifacts/contract.rs` was generated.
- I copied the bundled fixture unchanged to `tests/common/mod.rs` and wrote `tests/contract.rs`. `simplex test --no-simplex --show-output` ran 13 tests, all passing. They cover:
  - **Acceptance:** the correct preimage for three patterns (constant, patterned, leading-zero); and acceptance under varied version, locktime, sequence, and extra inputs/outputs.
  - **Rejection at the execution stage:** a wrong preimage, a single-bit flip, a byte-reversed preimage, an all-zero preimage, the target itself used as preimage, and the correct preimage against a different target.
  - **Rejection at other stages:** 31-byte and 33-byte witnesses fail at the `witness` stage, and a missing witness fails at `satisfaction`.
- Expected targets are computed with the fixture's independent `sha256` helper, not by the contract.

**Limitations**
- The tests are offline execution tests in the fixture's transaction environment. I did not run a regtest fund-and-spend flow, so chain inclusion is not tested.
- I did not verify the contract's CMR against a specific deployed target. Its metadata CMR uses the default arguments.
- The requested challenge has no known practical witness, so no acceptance test uses a real preimage of an unknown target. The acceptance tests use preimages I chose and derive the target from them.
- I removed the sample `simf/p2pk.simf` and its `todo!()` test. Project defaults for `Simplex.toml` were kept.