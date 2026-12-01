The contract compiles and is covered by the build, but **no execution tests ran**. The offline harness could not be made to work with the available SDK, so the acceptance/rejection behavior is unverified.

**Project:** `contract/` (created with `simplex init contract`)

- `simf/contract.simf` contains the spending program. The sample `p2pk.simf` and dummy test are removed.
- `simplex build` exits 0 and `src/artifacts/metadata.json` lists `contract.simf` (CMR `9b7de67c…`, default arguments). That CMR is not the deployed one. Rust bindings are generated in `src/artifacts/contract.rs`.

**Interface**

- Deployment parameters (fixed at instantiation): `RECIPIENT: Pubkey` (A), `SENDER: Pubkey` (B), `HASH: u256` (the given SHA-256 digest).
- Spender witness `PATH: Either<(u256, Signature), Signature>`:
  - `Left((preimage, sig))` (completion): asserts `SHA-256(preimage) == HASH`, then `bip_0340_verify` with RECIPIENT over `sig_all_hash`. No time check.
  - `Right(sig)` (cancellation): `bip_0340_verify` with SENDER over `sig_all_hash`, then `jet::check_lock_height(1000)`.
- No output, amount, fee, or signature-count constraints were added, since the request didn't ask for them.

**Validation**

- Compilation: `simplex build` passes and the generated metadata covers the contract.
- Execution: none. `simplex test --no-simplex --show-output` runs 0 tests and exits 4 ("no tests to run"). That is not validation.

**Why execution tests are missing**

- The skill's fixture (`assets/contract_test_fixture.rs`) targets smplx-std 0.0.12 / SimplicityHL 0.7.2. Pinning `=0.0.12` makes cargo need `aws-lc-rs`, which is not in the offline cache.
- With the scaffold's default `smplx-std = "0.3.0"` (SimplicityHL 0.9.0), the fixture does not compile. I probed the 0.9 API through compiler diagnostics for the satisfy/redeem/execute path and could not find it in the time available. I did not guess further.
- The drafted test cases are in `contract/pending/contract_execution_tests.rs.txt`, not compiled. They cover the completion and cancellation accept/reject cases, the boundary at 1000, final and time-based locktimes, a wrong preimage, and wrong or invalid signatures.

**Unverified claims**

- The hash literal being SHA-256 of 32 zero bytes is expected but not checked by a test.
- `check_lock_height(1000)` enforcing the effective-height rule is expected from the reference but not executed.

**Next steps:** provide a working SimplicityHL 0.9 execution path, or make the 0.0.12 graph resolvable offline. Then move the drafted cases into `tests/contract.rs` and run them.