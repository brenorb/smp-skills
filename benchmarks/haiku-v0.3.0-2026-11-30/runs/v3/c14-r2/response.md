The contract is built and all 22 offline execution tests pass. The spending program is at `contract/simf/contract.simf`.

**Interface**
- No deployment parameters. Key A is a fixed literal in `main`: `0x79be667e…1798`.
- One spend-time witness: `SIG: Signature` (64 bytes).
- Verification: `jet::bip_0340_verify((A, msg), SIG)`, where `msg = H(G || G || BE32(V) || BE32(L) || E || input_hash(i) || input_utxo_hash(i) || outputs_hash || issuances_hash || output_surjection_proofs_hash)`.
- `i` is `current_index()`. It selects `input_hash(i)` and `input_utxo_hash(i)` and is not added as bytes. `L` is the raw lock time.
- Compiled CMR in `src/artifacts/metadata.json`: `acbaacab7c2b8939824393078fa8eb2eec7dfa7aacda3ad7c576f6c803c1a344`.

**Validation**
- `simplex build` succeeded, and `metadata.json` lists `contract.simf` with the program.
- `simplex test --no-simplex --show-output`: 22 tests run, 22 passed.
- Acceptance (6): default transaction, other versions and lock times, extra outputs, executing the second input, a confidential output signed identically, and a change to another input's outpoint and amount.
- Rejection (16), each checked to fail in execution:
  - Wrong key, invalid signature, and a signature over `sig_all_hash` instead of the message.
  - Missing witness, which fails at satisfaction.
  - Changes to the version, raw lock time, genesis hash, internal key, the executing input's sequence, outpoint or UTXO, outputs, the surjection proof, and the executing index.
  - An issuance on the executing input.
  - Adding an ordinary input, which is rejected through `issuances_hash`.
- The expected digest in the tests is computed from native jets, not from the contract's code.

**Changes and limitations**
- `jet::lock_time()` is typed `u32` in this compiler, not `Lock` as `jets.md` says. The program uses it directly, and the tests confirm it is the raw value.
- The message is not unconditional under input addition. Adding any input changes `issuances_hash`, so the signature fails. This is the specified behaviour.
- The test oracle follows the same specification I implemented. A misreading of the spec would appear in both places, so the tests check consistency, not correctness of the reading.
- I removed the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs`. I added `hex = "0.4"` to `[dev-dependencies]` by editing `Cargo.toml`, since `cargo add` was not available.
- I temporarily removed `pub mod artifacts;` to run a diagnostic test, then restored it.
- The tests run locally on the offline execution environment. I did not run regtest, so there is no on-chain inclusion or consensus check.
- `tests/common/mod.rs` is the fixture, copied unchanged. The `test` output's stderr was truncated, so the counts come from the summary line.