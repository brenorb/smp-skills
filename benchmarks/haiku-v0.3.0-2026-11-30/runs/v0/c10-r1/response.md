The contract compiles and is covered by the build, but the execution tests did not run, so the spending logic has not been executed. The two active tests only check compilation and the fixture's key hashes.

**Contract** (`contract/simf/contract.simf`)
- Interface: no deployment parameters. Two spender witnesses, `A: u256` and `B: u256`, each exactly 32 bytes.
- Accepts only when `A != B` and `SHA-256(A) == SHA-256(B)`. There is no signature or other transaction constraint.
- Implemented with the `sha_256_ctx_8_*` jets and `eq_256`. The distinctness check is a `match` on `eq_256(a, b)` that panics when the values are equal.
- `simplex build` exited 0. `src/artifacts/metadata.json` includes `contract.simf` (CMR `3f7be22b…f649`), and the binding `src/artifacts/contract.rs` was generated.

**Validation**
- `simplex test --no-simplex --show-output`: 2 passed, 5 skipped (ignored).
  - Passed: `source_compiles_with_elements_jets` (the source compiles through `CompiledProgram`) and `fixture_key_hashes_are_distinct`.
  - Skipped: five execution rejection tests (identical witnesses, distinct values with different digests, and a 31-byte witness). They are marked `#[ignore]` because the fixture cannot build `WitnessValues` in this version.
- No acceptance test exists. No SHA-256 collision is known, so a positive case cannot be constructed.

**Limitations and deviations**
- **Simplex version:** the CLI is Simplex 0.3.0, not the 0.0.12 the skill documents. Pinning `=0.0.12` failed offline (`aws-lc-rs` was not provisioned), so I kept the scaffolded `smplx-std = "0.3.0"`.
- **Fixture adapted:** `tests/common/mod.rs` was copied from the skill's fixture and rewritten for the 0.3.0 API. It now compiles the source, parses and signs witnesses, and stops at satisfaction with an explicit "cannot construct WitnessValues" error. It supports only argument-free programs. The satisfy, redeem, prune, and BitMachine execution calls are not verified.
- **Not done:** no runtime execution of the contract, and no `cargo check --offline` run separately.
- **Removed scaffolding:** `simf/p2pk.simf` and `tests/p2pk_test.rs` were deleted. The probe file used during API discovery was also removed.

To finish, the fixture needs the correct 0.3.0 way to pass witness values to `satisfy`. Then the five ignored tests can be un-ignored, and a positive case still needs a real SHA-256 collision, which is not available.