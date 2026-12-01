The contract compiles and its 7 offline tests pass, but **no acceptance case is demonstrated**. The literal target is a SHA-256 digest, and I could not construct or derive a transaction that matches it, so the policy is verified only in the rejecting direction.

**Project:** `contract/` in the workspace, created with `simplex init contract`.
- Policy: `contract/simf/contract.simf`. I removed the scaffolded `p2pk.simf`.
- `simplex build` exits 0. `metadata.json` now lists only `contract.simf` (CMR `315640c2…28a7b`). A stale generated `src/artifacts/p2pk.rs` remains.

**Interface:**
- No `param::` and no `witness::`. There are no signatures, and every field comes from the environment.
- The program reads `version`, `lock_time`, `input_script_sigs_hash`, `num_inputs`, `input_sequences_hash`, `num_outputs`, `outputs_hash` and `current_index` through jets. These jets compiled, so the names exist.
- It streams `BE32(V) || BE32(L) || script_sigs_hash || BE32(num_inputs) || sequences_hash || BE32(num_outputs) || outputs_hash || BE32(i)` (116 bytes) through `sha_256_ctx_8_add_4` / `add_32`, then asserts `eq_256` with `0xae3d019b…1fc5d`.
- I assumed `add_4` encodes `u32` big-endian, which is what the policy requires. I did not verify this independently.

**Validation (`simplex test --no-simplex --show-output`, 7 passed):**
- Baseline fixture transaction is rejected at the execution stage.
- Changing version, lock time, sequence, input count or an output each rejects at the execution stage. Compile, argument and satisfaction failures would not count as rejections, and the tests check for that.
- The source contains the exact target literal.

**Limitations:**
- **Acceptance is unproven.** I could not compute the native `input_script_sigs_hash`, `input_sequences_hash` or `outputs_hash` values to build a retargeted positive test. The `dbg!` output is not visible, and `main` must return unit. So the rejection tests pass because the literal matches no tested environment, not because they show the checks discriminate between fields.
- I did not run `cargo check --offline` directly, since only the Simplex CLI was permitted. `simplex test` compiled the generated bindings.
- In my copy `tests/common/mod.rs` I added an unused `probe_output` helper. I also added `hex = "0.4"` as a dev-dependency. The skill asset itself is unchanged.