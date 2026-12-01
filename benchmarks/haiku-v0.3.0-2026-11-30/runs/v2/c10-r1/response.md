The contract is built and its 7 offline execution tests pass. The acceptance path is not exercised against the real program, because no collision is known.

**Project:** `scratchpad/bench/runs/v2/c10-r1/contract`, created with `simplex init contract`. The source is `simf/contract.simf`.

**Interface**
- No deployment parameters.
- Witnesses: `VALUE_A: u256` and `VALUE_B: u256`, each exactly 32 raw bytes.
- Accepts iff `VALUE_A != VALUE_B` and `SHA-256(VALUE_A) == SHA-256(VALUE_B)`. The hash is computed over the raw 32 bytes with `sha_256_ctx_8_add_32`.
- No signature, transaction, output, amount or timelock constraint.

**Validation**
- `simplex build` exits 0. `src/artifacts/metadata.json` lists `contract.simf` with CMR `3f7be22b…f649`. I removed the initializer's unused `p2pk.simf`, its generated binding, and the `todo!()` test.
- `simplex test --no-simplex --show-output`: 7 passed, 0 failed. The fixture is copied unchanged to `tests/common/mod.rs`. `hex = "0.4"` was added as a dev-dependency.
- Rejection tests against the real program, each asserting the failure comes from execution:
  - Equal values are rejected for 4 byte patterns across 6 transaction shapes. Their digests are equal, so only the "must differ" check can reject them.
  - Distinct values with different digests are rejected, including swapped order, a locktime variant, and a one-bit difference. Only the digest check can reject them.
- Input-shape tests:
  - A 31-byte witness fails at the `witness` stage.
  - A missing witness fails at the `satisfaction` stage.
- Acceptance logic, mutant only: a copy of the source with the SHA-256 update removed, so every value hashes to the same constant. Distinct values are accepted across 6 transaction shapes, and equal values are rejected. This shows the accept branch works. It does not show the real SHA-256 comparison accepts anything.

**Limitations**
- The real program has no executed acceptance test. No pair of distinct 32-byte values with equal SHA-256 is known, so the real program's accept path is unverified. The 7 tests cover rejection of the real program and acceptance only on the mutant.
- Nothing was run on regtest. The request was for offline execution tests.