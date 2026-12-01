The vault contract compiles, but I could not run any execution tests, so the behavior is unverified. The offline test harness does not work in this environment.

**Interface** (`contract/simf/contract.simf`)
- Parameters: `HOT_KEY: Pubkey` (A) and `COLD_KEY: Pubkey` (B), fixed at instantiation.
- Witness: `SPEND: Either<Signature, Signature>`.
- `Left(sig)` is the hot path. It requires transaction version ≥ 2 and a qualifying input with relative block distance ≥ 1000, then a BIP340 signature by `HOT_KEY` over `jet::sig_all_hash()`.
- `Right(sig)` is the cold path. It is a BIP340 signature by `COLD_KEY` over `jet::sig_all_hash()`, with no time check.
- No output, destination, amount, or fee constraints.

**Aggregate distance**
- `jet::tx_lock_distance` and `jet::check_lock_distance` do not exist in the toolchain the project resolved (smplx-std 0.3.0), so I could not call them.
- I reproduced C05 with `jet::input_sequence(i)` and `jet::parse_sequence`. `parse_sequence` excludes disabled (bit 31) and time-based (bit 22) sequences and returns the low-16-bit distance.
- The hot check accepts when some input qualifies with distance ≥ 1000. That is equivalent to the C05 max rule for a ≥ 1000 threshold.
- Limitation: there are no loops, so only inputs 0–15 are scanned. A hot spend with more than 16 inputs whose only qualifying input is at index ≥ 16 is wrongly rejected. The check fails closed, never accepts incorrectly.

**Validation**
- `simplex build` exits 0 under both smplx-std 0.0.12 and 0.3.0. `metadata.json` covers `contract.simf`, and `src/artifacts/contract.rs` was generated.
- `tests/contract.rs` has 23 cases covering both branches. They include the 999/1000/1500 boundaries, version 1, the other-input and max rules, disabled and time-based flags on both inputs, the low-16-bit mask, invalid and cross-key signatures, and altered-transaction rejection. A fixture check confirms `@PK1` is key A and `@PK2` is key B.
- **No tests ran.** `simplex test --no-simplex --show-output` fails at two levels:
  - With `smplx-std = "=0.0.12"` (the skill's pin, which the fixture targets), cargo cannot resolve offline. It needs `aws-lc-rs` 1.19, which is not in the offline cache.
  - With `smplx-std = "0.3.0"` (what `simplex init` wrote), cargo resolves, but the unchanged skill fixture does not compile. Its `TemplateProgram` API (`new_with_unstable`, `parameters`, `witness_types`, two-argument `instantiate`) does not exist in simplicityhl 0.9. I probed several replacement methods without finding the satisfy/redeem path.
- `cargo check --offline` was not run separately.

**Project state**
- `Cargo.toml` is pinned to `=0.0.12`, which matches the fixture. `hex = "0.4"` is a dev-dependency.
- The scaffold `p2pk.simf` and its dummy test were removed.
- `tests/common/mod.rs` is the skill fixture, copied unchanged.

**To finish:** either make the offline cache resolve smplx-std 0.0.12, or port the fixture to the simplicityhl 0.9 API in the 0.3.0 SDK. Then run `simplex test --no-simplex --show-output` and fix any failing cases.