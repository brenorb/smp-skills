The contract is built and its six offline tests pass, but the production literal has never been shown to accept a transaction. No preimage for `ae3d…1fc5d` is known, so the program currently accepts nothing that I can construct.

**Project:** `contract/` (created with `simplex init contract`)
- Program: `contract/simf/contract.simf`. The sample `p2pk.simf` and its dummy test were removed.
- `Simplex.toml` sets `src_dir = "./simf"`, `simf_files = ["*.simf"]`, `out_dir = "./src/artifacts"`.
- `simplex build` exits 0 and `src/artifacts/metadata.json` lists `contract.simf` (CMR `892ad6e2…0339e9`). The source also typechecks through the compiler-probe test (`tests/diagnose.rs`).

**Interface**
- No deployment parameters, witnesses, or signatures. Everything comes from the environment.
- The program computes `SHA256(BE32(version) || BE32(lock_time) || input_script_sigs_hash || BE32(num_inputs) || input_sequences_hash || BE32(num_outputs) || outputs_hash || BE32(current_index))` with the native jets `sha_256_ctx_8_*`, `version`, `lock_time`, `num_inputs`, `num_outputs`, `current_index`, `input_script_sigs_hash`, `input_sequences_hash` and `outputs_hash`. It then asserts equality with the literal `0xae3d019b30529c6044d2b3d7ee2e0ee5db51a7f05ed5db8f089cd5d455f1fc5d`.
- The 116-byte preimage is built as 4+4+32+4+32+4+32+4 bytes.

**Validation** (`simplex test --no-simplex --show-output`: 6 passed, 0 skipped)
- `production_literal_rejects_fixture_transaction`: the fixture transaction is rejected at the execution stage.
- `production_literal_rejects_each_altered_transaction_field`: version 1 and 3, nonzero locktime, final and zero sequence, a second input, and a post-signing output change are all rejected at execution.
- `self_referential_variant_*` (2 tests): a test-only variant replaces the literal with the in-program digest. It shows the accepting path runs in the fixture environment. It is not a policy test.
- `source_pins_the_requested_target_literal` and `source_compiles`: literal and compile checks.
- The execution tests use `tests/common/mod.rs`, copied unchanged from the bundled fixture, with `hex` added as a dev-dependency.

**Limitations**
- **No positive acceptance of the requested policy.** Acceptance requires a transaction whose native fields hash to the literal. I know no such transaction and cannot find a SHA-256 preimage offline. If you have the intended transaction, its field values would let me build a real acceptance test.
- The fixture environment is minimal: one input (or two in the second-input case), one output, empty scripts, zero genesis hash. The hash semantics of `input_script_sigs_hash`, `input_sequences_hash` and `outputs_hash` are the native jets as named; I did not verify their byte definitions offline.
- `cargo check --offline` was not run directly, because only the Simplex CLI was permitted. The generated bindings were compiled by `simplex test`.
- Nothing was run on a node, so there is no consensus or inclusion validation.