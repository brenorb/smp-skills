The contract builds and all 16 offline tests pass. One caveat matters most: the published digest `ae3d…1fc5d` did not match any transaction I tested, so the shipped program rejects every transaction I could construct. Acceptance was verified only with the literal swapped for a computed digest.

**Interface**
- Source: `contract/simf/contract.simf`. Entry point `fn main()` takes no parameters and no witnesses.
- Computes `SHA256(BE32(version) || BE32(lock_time) || input_script_sigs_hash || BE32(num_inputs) || input_sequences_hash || BE32(num_outputs) || outputs_hash || BE32(current_index))`, a 116-byte preimage, and asserts it equals `0xae3d019b30529c6044d2b3d7ee2e0ee5db51a7f05ed5db8f089cd5d455f1fc5d`.
- Every field comes from a native jet. `lock_time()` returns the raw `u32` directly, so there is no height/time split.
- Build artifact: `src/artifacts/metadata.json` lists `contract.simf` with CMR `d958250c…2708e`.

**Validation (`simplex test --no-simplex --show-output`: 16 passed, 0 failed)**
- Positive path: a copy of the source with the literal replaced by the digest computed for the test transaction. Covers default, versions 1 and 3, height and time locktimes (including 500000000 and u32::MAX), two inputs at index 1, three outputs with mixed sequences.
- Each committed field is rejected when changed (version, locktime, sequences, script_sigs, input count, executing index, output count, output amount/script/asset). Rejections are checked to occur at the execution stage.
- Fields outside the formula (outpoint, spent amount/asset/script, genesis) do not change acceptance.
- The published literal rejects the default transaction and several probe transactions at execution.
- The test helper computes the expected digest in Rust from the transaction fields and native jet outputs, cross-checked against the jets.

**Limitations**
- No transaction in my tests matches the published literal, so the program as shipped is effectively unspendable. Either the literal is wrong for the intended transaction shape, or the intended transaction needs fields I did not model. I did not change the predicate.
- Chain inclusion and consensus were not tested; there is no regtest run here.
- Changes to the scaffold: removed the sample `p2pk.simf` and its dummy test, copied the fixture unchanged to `tests/common/mod.rs`, and added `hex = "0.4"` as a dev-dependency. `src/lib.rs` retains `pub mod artifacts;`.