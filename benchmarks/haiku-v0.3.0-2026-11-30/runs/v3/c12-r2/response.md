The contract is built and all 14 offline tests pass. One caveat up front: the target literal `ae3d…1fc5d` has no known preimage transaction, so no test shows that the literal itself is accepted by a real transaction.

**Project:** `contract/` (created with `simplex init contract`)

**Contract:** `contract/simf/contract.simf`
- No parameters and no witnesses. The entrypoint reads `version`, `lock_time` (raw), `input_script_sigs_hash`, `num_inputs`, `input_sequences_hash`, `num_outputs`, `outputs_hash` and `current_index` from the environment.
- It computes `SHA-256(BE32(V) || BE32(L) || script_sigs_hash || BE32(num_inputs) || sequences_hash || BE32(num_outputs) || outputs_hash || BE32(i))` with the `sha_256_ctx_8_*` jets and asserts `eq_256` against `0xae3d019b…1fc5d`.
- Build: `simplex build` succeeded and `metadata.json` lists `contract.simf` (default-argument CMR `315640c2…28a7b`). The program has no arguments, so this CMR is the deployed one.

**Validation:** `simplex test --no-simplex --show-output` ran 14 tests, all PASS.
- The spec digest is computed independently in the test from native `Env` jets. For a chosen transaction, the test substitutes that digest into a copy of the source and expects acceptance. This checks that the contract matches the formula.
- Rejections (checked as `execution` failures, not as fixture errors):
  - version, raw lock time, input count, input sequence, input script_sig, output count, output amount, output script, executing index.
- Acceptances where the commitment does not cover the field: input outpoints, spent UTXO amount/asset/script, another input's UTXO amount, genesis hash, internal key.
- The unmodified target literal rejects the default transaction.

**Limitations:**
- The literal `ae3d…` was not shown to be reachable by any transaction. Acceptance was tested with a substituted digest in a copy of the source, not with the literal itself.
- The test harness is offline; no regtest or consensus-level check was run.
- The contract checks transaction fields only. It does not check amounts, signatures, or the spent UTXO.

**Project changes:** I removed the initializer's `p2pk.simf` sample and dummy `p2pk_test.rs`. I added `hex = "0.4"` under `[dev-dependencies]` and copied the bundled fixture unchanged to `tests/common/mod.rs`. `skill/` and `toolbox/` were not modified.