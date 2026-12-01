The contract is built and all 23 offline execution tests pass. The shipped literal is not satisfiable by any transaction I could construct, so as delivered the program rejects every spend I tested.

**Project:** `contract/` (created with `simplex init contract`)
- `simf/contract.simf`: the program. `simplex build` compiles it and `metadata.json` lists `contract.simf` (CMR `d2402c51…1154d`).
- `tests/common/mod.rs`: the skill's execution fixture, copied unchanged.
- `tests/contract.rs`: the test suite.
- I removed the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs`, and added `hex = "0.4"` under `[dev-dependencies]` by hand, since I could not use `cargo add`.

**Interface**
- No parameters, no witnesses, no signatures. `fn main()` takes no arguments.
- Preimage (116 bytes): `BE32(version) || BE32(lock_time) || input_script_sigs_hash || BE32(num_inputs) || input_sequences_hash || BE32(num_outputs) || outputs_hash || BE32(current_index)`, hashed with SHA-256 via `sha_256_ctx_8_*`.
- Every component is read from a native jet. `lock_time()` is the raw nLockTime, which the compiler accepts as `u32`.
- The assertion is `eq_256(digest, 0xae3d019b…1fc5d)`, the literal exactly as requested.

**Validation**
- Acceptance: the tests substitute the literal in a copy of the source with the commitment computed from the test transaction, independently from native jets. The contract then accepts that transaction. This covers the default transaction, a 2-input/3-output transaction at index 0 and index 1, and raw lock times on both sides of the 500000000 boundary, including with all sequences final.
- Rejection: each committed field changed alone is rejected at the `execution` stage. The fields are version, raw lock time, executing index, input count (add and remove), input sequence, input script_sig, output count (add and remove), output amount, output script, output asset and output order.
- Fields outside the preimage are accepted: input outpoints, input amounts and assets, annexes, genesis hash and internal key.
- The shipped literal rejects the default transaction and the multi-input transaction.
- Result: `simplex test --no-simplex --show-output` gives `23 tests run: 23 passed, 0 skipped`, exit 0.

**Limitations**
- The literal `ae3d019b…1fc5d` has no known preimage. I found no transaction that hashes to it, and finding one would require breaking SHA-256. The request does not say which transaction produced it. If you have that transaction, its fields must reproduce the literal exactly; otherwise the program can never be spent as written.
- Acceptance is shown only with the substituted literal. The shipped literal has no accepting test.
- I did not run regtest, so consensus inclusion is not tested. Nothing here checks the chain tip or any UTXO age.