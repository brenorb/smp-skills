The contract is built and all 10 offline execution tests pass.

**Interface**
- Project: `contract/`, source `contract/simf/contract.simf`. No deployment parameters; keys A, B, C are literals in the program.
- Witnesses: `SIG_A`, `SIG_B`, `SIG_C`, each `Option<Signature>`.
- Each present signature is verified with `jet::bip_0340_verify((key, jet::sig_all_hash()), sig)` against its own slot's key. Absent slots count 0.
- The spend passes only when the count is exactly 2. Any present invalid signature fails the spend, whatever the count.

**Build**
- `simplex build` exits 0. `src/artifacts/metadata.json` lists `contract.simf` and `contract.rs` is generated.
- Compilation and the bindings were confirmed through `simplex test`, which compiles the crate. I did not run `cargo check --offline` directly, since only the Simplex CLI was permitted.

**Tests** (`contract/tests/contract.rs`, using the skill's fixture copied to `tests/common/mod.rs`)
- `simplex test --no-simplex --show-output`: 10 tests run, 10 passed, 0 failed.
- Accepts: each of the three valid pairs (A+B, A+C, B+C).
- Rejects: zero signatures; one valid signature for each slot; all three valid; two valid plus an invalid third (each slot in turn); two present with one invalid; a valid signature from the wrong key in a slot; a valid pair against a transaction altered after signing.
- Rejects with a missing `SIG_C` witness (the test only checks that the run fails, not which stage).
- Exhaustive: all 27 combinations of absent / valid / invalid per slot. Exactly 3 are accepted, as expected.
- Rejections are asserted at the `execution` stage, so they are not witness or parsing mistakes.

**Limitations**
- The fixture's secrets 1, 2, 3 yield the x-only keys A, B, C, so the tests sign with the matching keys. The positive tests would fail if that mapping were wrong.
- The execution fixture uses a synthetic one-input, one-output transaction with empty scripts. It is not a funded chain transaction and was not broadcast, and there was no regtest or consensus run.
- The program sets no output, amount, timelock or fee constraints. Spending needs no covenant, so the policy is only a signature gate.
- I removed the scaffolded `simf/p2pk.simf` and `tests/p2pk_test.rs` and replaced the `Simplex.toml` with the minimal `[build]` section. I also added `hex = "0.4"` to `[dev-dependencies]`.