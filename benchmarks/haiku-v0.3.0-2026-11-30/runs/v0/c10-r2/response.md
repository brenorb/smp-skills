The contract compiles and its build artifact is registered, but the acceptance and rejection behavior is not execution-tested. The test harness from the skill would not compile against the SimplicityHL version this environment provides, so I removed it.

**Interface** (`contract/simf/contract.simf`)
- No deployment parameters.
- Witnesses: `witness::FIRST` and `witness::SECOND`, both `u256` (32 bytes, `0x` plus 64 hex digits).
- Accepts only when `FIRST != SECOND` and `SHA256(FIRST) == SHA256(SECOND)`. The inequality is a `match` on `jet::eq_256` that panics on equality. The digests are computed with the `sha_256_ctx_8` jets and compared with `assert!(jet::eq_256(...))`.
- No signature or transaction constraint, as requested.

**Validation**
- `simplex build` passed. `src/artifacts/metadata.json` covers `contract.simf` with CMR `56f80aac9f6af7b0d7dd62ef403a74a3aa12190cb326b8793c638036b991bdea`.
- `simplex test --no-simplex --show-output`: 1 test ran and passed. It compiles the contract through the SDK and checks that the CMR matches the build metadata. This confirms compilation only; it does not exercise the policy.
- No acceptance or rejection execution tests ran, so the policy's runtime behavior is unverified.

**Limitations and deviations**
- **No execution tests.** I first wrote a fixture-based harness, which the skill supplies. It targets SimplicityHL 0.7.2's API. `simplex init` resolved `smplx-std 0.3.0` (SimplicityHL 0.9.0), and that version has no matching `TemplateProgram` or satisfaction API; I probed the names and none exist. Pinning `=0.0.12` as the skill specifies failed offline because `aws-lc-rs 1.19.0` is not cached. I kept the provisioned 0.3.0 and removed the harness. I did not write a stub or a substitute program.
- **Positive path not tested.** Accepting requires two distinct inputs with equal SHA-256, and no such pair is known. The only way to check acceptance would be a collision, so this is an inherent limit of the policy, not a gap in the test.
- **Rejection cases I intended** (not run): equal inputs, distinct inputs with different digests, a missing witness, and a 31-byte witness.
- `Cargo.toml` still lists `hex = "0.4"` as a dev-dependency. The current test uses it.