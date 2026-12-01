The contract is built and all 23 execution tests pass.

**Project:** `contract/` (created with `simplex init contract`). The program is in `contract/simf/contract.simf`, and its artifact is in `src/artifacts/`.

**Interface**
- Deployment parameters (fixed at instantiation): `SENDER: Pubkey` (A) and `RECIPIENT: Pubkey` (B).
- Witnesses (spender data):
  - `SENDER_SIG: Signature`, always verified against `SENDER`.
  - `RECIPIENT_SIG: Option<Signature>`:
    - `Some(sig)`: cooperation. The recipient signature is verified against `RECIPIENT`, with no time restriction.
    - `None`: recovery. `jet::check_lock_height(1000)` must pass.
- Both signatures are BIP340 over `jet::sig_all_hash()`.

**Validation**
- `simplex build` exited 0. `metadata.json` lists `contract.simf` with CMR `58f478a41a529748e43d6f98f3b010e3a6e2d6f0bb178a7ab8160ccc8f4cbd90`, and the Rust binding was generated.
- `simplex test --no-simplex --show-output`: 23 tests run, 23 passed. The tests use the fixture in `tests/common/mod.rs` and cover:
  - Cooperation accepts at any locktime, including 0, 999, 1000, 1001, the time-range value 500000000, and `u32::MAX`, and with a final sequence.
  - Recovery accepts at 1000, 1001, 2000000, and 499999999.
  - Recovery rejects 0, 1, 999, time-based locktime 500000000, and a final sequence.
  - Invalid or wrong-key sender signatures are rejected in both branches. Wrong-key recipient signatures and invalid recipient signatures are rejected in cooperation.
  - A present but invalid recipient signature cannot fall back to recovery.
  - Mutating an output after signing is rejected in both branches.
  - Parameters bind the keys: with `SENDER = B`, A's signature is rejected.
- Rejections were checked to be `execution`-stage, so they are policy failures rather than fixture or witness-parsing errors.

**Choices and limitations**
- The request said recovery is selected by "omitting" the recipient signature. I implemented that as an explicit `None`. An entirely absent `RECIPIENT_SIG` entry fails at satisfaction, before any policy runs.
- Acceptance tests confirm that fixture key 1 is A and key 2 is B. Key 3 (C) is unused.
- The contract adds no upper deadline and no output, asset, fee, or exact-count checks, as the shared conventions require. Recovery therefore stays available after cooperation becomes possible, and sender-only recovery needs no recipient cooperation once height is at least 1000.
- Not run: `cargo check --offline` (only the Simplex CLI is permitted here), regtest or integration tests, and mutation testing of the test suite.
- Scaffolding removed: `simf/p2pk.simf` and `tests/p2pk_test.rs`. Added the `hex = "0.4"` dev-dependency to `Cargo.toml`, as the fixture requires.