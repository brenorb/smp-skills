The contract is built and its 11 offline execution tests pass, but no acceptance path is exercised: no accepting witness pair is known, so the tests cannot produce one.

**Project:** `contract/` (created with `simplex init contract`, Simplex 0.3.0). I removed the scaffolded `simf/p2pk.simf` and `tests/p2pk_test.rs`.

**Interface**
- Program: `simf/contract.simf`, no deployment parameters.
- Witnesses: `FIRST: u256` and `SECOND: u256`, each exactly 32 bytes. Hex witness values are `0x` plus 64 hex digits.
- Acceptance: `SHA256(FIRST) == SHA256(SECOND)` and `FIRST != SECOND`. The program uses the native `sha_256_ctx_8` jets, `eq_256` and no signature or transaction checks.

**Build:** `simplex build` exited 0. `src/artifacts/metadata.json` lists `contract.simf`, and `src/artifacts/contract.rs` was generated. Default CMR is `7a2ee703…02d5`.

**Tests:** `simplex test --no-simplex --show-output` ran 11 tests, all passing (exit 0), after one unused-import warning was fixed.
- Rejections (stage `execution`): different digests, a single-bit difference, identical values (digests equal, distinctness check fails), identical all-zero and all-ones values, and identical witnesses under varied transaction fields (version, locktime, sequence).
- Rejections at other stages: missing `SECOND` (satisfaction), and 31- and 33-byte witnesses (witness-parsing).
- SHA-256 helper validation: an inline probe program checks the helper against reference digests from the `sha256` library, and rejects a wrong digest. This is a probe, not the policy.

**Limitations**
- **No acceptance test.** A positive case would need a SHA-256 collision on distinct 32-byte inputs, which is not known. The accept path is only covered structurally, not by execution.
- `cargo check --offline` was not run, because only the Simplex CLI was permitted. The generated bindings were compiled as part of `simplex test`.
- The test fixture is the bundled `contract_test_fixture.rs`, copied unmodified to `tests/common/mod.rs`. I added `hex = "0.4"` to `[dev-dependencies]`.