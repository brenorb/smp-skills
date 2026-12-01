The contract compiles and its 5 offline execution tests pass, but **no acceptance case is demonstrated**. The fixed digest literal is not produced by any transaction I could construct, so the tests only show rejection.

**Project:** `contract/` (created with `simplex init contract`)
- `simf/contract.simf`: `fn main()` takes no parameters or witnesses. It reads `version`, `lock_time`, `input_script_sigs_hash`, `num_inputs`, `input_sequences_hash`, `num_outputs`, `outputs_hash` and `current_index` from the environment, streams them through SHA-256 in the specified order (4-byte values via `add_4`, hashes via `add_32`), and asserts equality with `0xae3d019b…1fc5d` using `jet::eq_256`.
- `Simplex.toml`: `[build]` set to the reference layout. I removed the sample `p2pk.simf` and dummy test.
- `tests/common/mod.rs`: copy of the bundled fixture, unchanged. `Cargo.toml` gained `hex` as a dev-dependency.
- `tests/contract.rs`: the policy tests.

**Validation**
- `simplex build` exited 0. `src/artifacts/metadata.json` lists `contract.simf` with CMR `315640c2…28a7`, and `contract.rs` was generated.
- `simplex test --no-simplex --show-output`: 5 of 5 passed. The tests cover the default fixture transaction, and tampering with version (1, 3), lock time (1, 500000001), sequences (0xffffffff, extra input), and an output after signing. Each rejection was confirmed to occur at the `execution` stage, not compilation.

**Limitations**
- **No acceptance test.** The fixed literal would need a SHA-256 preimage. I tried a probe with `dbg!` to read the digest of a fixture transaction; it produced no visible output, so I dropped it.
- **Rejection tests are weak.** Every fixture transaction fails the literal comparison, so they would also pass for a program that always fails. They do not show that each field is bound to the digest.
- **Unverified semantics.** The jet names compile, but I did not confirm that `add_4` serializes `u32` as big-endian or that each `*_hash` jet matches the native definition. These are only checked by an accepting test, which I could not build.
- I did not run `cargo check --offline` separately; the test run compiled the generated bindings.