The contract is built and all 7 offline execution tests pass. The fixed literal as written is not met by any transaction I tested, so there is no acceptance test against it. Acceptance is shown only with the literal replaced in a test copy.

**Project:** `contract/` (created with `simplex init contract`)
- `simf/contract.simf`: the commitment program. It has no parameters and no witnesses.
- `tests/common/mod.rs`: the bundled fixture, copied unchanged.
- `tests/contract.rs`: my acceptance and rejection tests.
- I removed the initializer's `p2pk` sample files and added `hex = "0.4"` under `[dev-dependencies]`.

**Interface**
- No deployment parameters and no spender witnesses. The program reads `version`, `lock_time`, `input_script_sigs_hash`, `num_inputs`, `input_sequences_hash`, `num_outputs`, `outputs_hash` and `current_index` from the transaction environment.
- It hashes them in the requested order with SHA-256 (`sha_256_ctx_8_*`, 4-byte fields for the integers, 32-byte fields for the hashes). It then asserts `eq_256` against `0xae3d019b…1fc5d`.
- `simplex build` produced `src/artifacts/metadata.json` with `contract.simf` and the generated bindings.

**Validation (`simplex test --no-simplex --show-output`: 7 passed, 0 failed)**
- The literal as written rejects the default and rich fixture transactions, and each rejection comes from execution.
- The program takes no witness; supplying one is rejected at the witness stage.
- With the literal replaced by the commitment of the test transaction, both the default and a rich multi-input, multi-output transaction are accepted.
- Changing any committed field alone is rejected: version, lock time, an input sequence, an input script_sig, an added or removed input, an added or removed output, an output amount, script or asset, and the current index.
- Changing uncommitted fields keeps the same commitment: input outpoint, input UTXO amount, script and asset, issuance, annex, genesis and internal key.

**Limitations**
- No preimage of the fixed literal is known, so the program as written cannot be shown to accept any transaction. The acceptance tests prove only the logic of the commitment, not that the given literal is satisfiable.
- The expected commitment in the tests is built from the same native jets the program uses. It is independent of the contract's code, but it does not verify the jets' byte encoding beyond the fixture's documented big-endian convention.
- Execution was offline only. I did not run regtest or consensus validation.
- I took `lock_time()` as the raw `u32`; it compiled that way.