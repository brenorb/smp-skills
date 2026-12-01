The challenge contract is built, compiles, and passes 8 offline execution tests. The real policy has no executed acceptance case, because no distinct pair with equal SHA-256 is known.

**Project:** `contract/` (created with `simplex init contract`)
- Contract: `contract/simf/contract.simf`
- Build: `simplex build` succeeded. `src/artifacts/metadata.json` lists `contract.simf` (CMR `8717de0a…f497f2`). The program has no deployment parameters, so this CMR is the deployed commitment.
- Tests: `contract/tests/contract.rs`, using the unchanged fixture copied to `tests/common/mod.rs`.

**Interface**
- No parameters.
- Witness `FIRST: u256` and witness `SECOND: u256`, each exactly 32 raw bytes (64 hex digits).
- Accept iff `FIRST != SECOND` and `SHA256(FIRST) == SHA256(SECOND)`.
- No signature, output, input, fee, timelock or asset constraint.

**Validation**
- `simplex test --no-simplex --show-output`: 8 of 8 passed.
  - Rejected: equal values, including equal values whose hashes match; distinct values with different hashes (several cases, including a one-bit difference); a missing witness (stage `satisfaction`); wrong-length witnesses (stage `witness`); and unrelated transaction fields with equal or unequal values.
  - Acceptance control flow: a test-only copy with `sha256_32` replaced by a constant, so every distinct pair collides, is accepted. The same copy still rejects equal values.
  - `sha256_32` matches the fixture's native SHA-256 over the raw 32 bytes, for a matching expected value. A wrong expected value is rejected.

**Limitations**
- The real policy's acceptance path is not executed. The accepting tests use mutated source, and I labelled them as such in the test file. Finding a real witness pair is infeasible with current SHA-256 knowledge.
- Only offline execution was run. No regtest or broadcast test was run.
- I removed the scaffold `simf/p2pk.simf`, `tests/p2pk_test.rs` and `src/artifacts/p2pk.rs`.
- No Cargo CLI was available, so I edited `Cargo.toml` by hand to add `hex = "0.4"` as a dev-dependency. The tests compiled with it.
- `Simplex.toml` was set to the reference's `[build]` settings (`src_dir = "./simf"`, `out_dir = "./src/artifacts"`).