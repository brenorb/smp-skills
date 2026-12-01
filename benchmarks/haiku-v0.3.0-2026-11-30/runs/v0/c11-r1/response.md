The contract builds and is covered by the build, but I could not run any execution tests. The test suite does not compile against the installed SDK, so `simplex test` currently fails with exit 101 and zero tests ran.

**Project:** `contract/` (created with `simplex init contract`)

**Contract:** `contract/simf/contract.simf`
- Deployment parameter: `param::EXPECTED_HASH: u256`, the 32-byte SHA-256 digest.
- Spend witness: `witness::PREIMAGE: u256`, exactly 32 raw bytes.
- Logic: SHA-256 the 32 witness bytes with `sha_256_ctx_8_init/add_32/finalize`, then `assert!(jet::eq_256(digest, expected))`.
- No signature, output, locktime, or other transaction constraint.
- No hash literal was supplied, so none is baked in; the deployer must supply `EXPECTED_HASH`.

**Validation done:**
- `simplex build` exits 0. `src/artifacts/metadata.json` lists `contract.simf`, and `contract.rs` was generated. The metadata CMR uses default arguments, so it is not a deployed commitment.
- Removed the scaffolded `p2pk.simf` and dummy test.

**Validation not done:**
- `tests/contract.rs` has 9 intended cases: accept the exact preimage, accept across several transaction variants, reject a wrong 32-byte preimage, a zero preimage, a double-hash witness, a mismatched deployment hash, and 31/33-byte witnesses, and reject a short deployment hash. None of them executed.
- The skill's execution fixture (copied to `tests/common/mod.rs`) targets SimplicityHL 0.7.2. The installed `smplx-std` 0.3.0 uses SimplicityHL 0.9.0, so the fixture fails to compile. I patched two calls, but `TemplateProgram::new`, `parameters()`, `witness_types()`, `instantiate` (signature and return type), `commit()`, and `satisfy()` still don't match.
- Pinning `smplx-std = "=0.0.12"` (what the skill specifies) failed offline because `aws-lc-rs` isn't cached. I reverted to 0.3.0.
- The SDK's `Program::finalize` needs a PSET and network, which I could not drive offline.
- Probing with the compiler was the only permitted way to learn the API; I did not read dependency sources.

**Next step:** Port the fixture's environment-and-execute path to the 0.9 `simplicityhl` API, or use a `smplx-std` version whose dependencies are cached offline. Then `simplex test --no-simplex --show-output` should run the 9 cases. Until then, the contract is compiled but not validated by execution, and the test target breaks `simplex test`.