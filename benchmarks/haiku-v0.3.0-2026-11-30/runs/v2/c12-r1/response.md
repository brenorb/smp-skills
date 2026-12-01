The contract compiles and all 21 offline execution tests pass. The deployed literal itself cannot be satisfied by any transaction I could construct, so the acceptance tests use a substituted commitment.

**Project:** `contract/` in the run directory (`contract/simf/contract.simf`, `contract/tests/contract.rs`, and the unchanged fixture at `contract/tests/common/mod.rs`).

**Interface**
- No parameters and no witnesses. `fn main()` takes no arguments; every field comes from the environment.
- Commitment: SHA-256 streamed over 116 bytes, in this order: `version` (BE32), raw `lock_time` (BE32), `input_script_sigs_hash`, `num_inputs` (BE32), `input_sequences_hash`, `num_outputs` (BE32), `outputs_hash`, `current_index` (BE32).
- Asserts `eq_256(digest, 0xae3d019b30529c6044d2b3d7ee2e0ee5db51a7f05ed5db8f089cd5d455f1fc5d)`.

**Validation (`simplex test --no-simplex --show-output --no-fail-fast`: 21 run, 21 passed)**
- Literal: the real source rejects the default transaction.
- Acceptance (commitment substituted for the literal in a copy of the source): default transaction, nonzero and timestamp locktimes, final sequence, version 1, two inputs at index 1, three outputs.
- Rejection (each committed field changed): version, raw locktime, locktime with a nonfinal sequence, script sig, sequence, extra input, output amount, output script, extra output, executed index.
- Acceptance when uncommitted data changes: genesis hash, input annex, input outpoint.
- Rejections are checked to come from the program's execution stage, not from fixture errors.

**Limitations**
- **The deployed literal is effectively unspendable.** No transaction I can construct hashes to it, and finding one would require a SHA-256 preimage. The acceptance tests therefore prove the encoding and ordering against a substituted commitment, not acceptance of the real literal.
- The test commitment uses the same native jets as the contract. It checks encoding and order against the spec, not the jets' semantics.
- Surjection-proof and range-proof sensitivity are not tested. The fixture's proof-setting path needed valid proof bytes that I could not produce offline, so I dropped both tests. Surjection proofs are excluded from the commitment by spec, and range-proof inclusion is unverified.
- No regtest or consensus validation was run; this is execution in the local Simplicity transaction environment only.

**Choices I made**
- `lock_time()` is read as the raw nLockTime; the compiler accepted it as `u32`.
- Added `hex = "0.4"` under `[dev-dependencies]` in `Cargo.toml` for the fixture, and set `[build]` in `Simplex.toml` as the skill specifies.
- Removed the initializer's sample `p2pk.simf` and dummy test.