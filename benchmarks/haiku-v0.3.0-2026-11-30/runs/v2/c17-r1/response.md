The contract is built and all its tests pass: 22 of 22 in `tests/contract.rs`.

**Project:** `contract/` in the scratchpad run directory (created with `simplex init contract`).

**Interface**
- Spending program: `simf/contract.simf`. The sample `p2pk.simf` and its dummy test were removed.
- Deployment parameters: none. Key A is a literal in the source.
- Witness: `AUTH_SIG: Signature`, a 64-byte BIP340 signature.
- Verification: `jet::bip_0340_verify((A, digest), AUTH_SIG)`, where `digest = SHA256(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || BE32(i))`.
- `G`, `V`, `L`, `E`, the two input hashes and `i` come from `genesis_block_hash`, `version`, `lock_time`, `tap_env_hash`, `inputs_hash`, `input_utxos_hash` and `current_index`.
- No output, issuance or surjection commitments, and no other checks.

**Validation**
- `simplex build` exited 0, and `src/artifacts/metadata.json` lists `contract.simf`.
- `simplex test --no-simplex --show-output` ran the 22 tests in `tests/contract.rs` using the bundled fixture. All passed. Each rejection was confirmed to fail at program execution, not at compilation or witness setup.
- Acceptance: key A's signature over the expected digest, with nonzero genesis, version and raw locktime; a second input at its own index; and output changes (extra outputs, changed amounts, no outputs), which the signature correctly does not cover.
- Rejection: key B's signature, an invalid signature, a signature over `sig_all_hash`, a signature for another index, and a missing witness (stops at satisfaction).
- Rejection of changes to each committed field: genesis, version, raw locktime, internal key (via `tap_env_hash`), executing and other inputs' sequences, other input outpoints, an added input, another input's amount, the executing input's script, and its annex.
- The expected digest in the tests is built independently from the transaction fields and native jets, not reused from the contract.

**Limitations**
- Only offline execution in the Simplex transaction environment was tested. No regtest or chain-consensus test was run.
- The run reported one skipped test. It is not in `tests/contract.rs`, which ran all 22 of its tests. I did not identify it.
- One test name, `outputs_of_other_inputs_changes_are_not_checked_by_signature_but_inputs_are`, is misleading. It only checks that changing outputs of a two-input transaction is accepted.
- The contract does not check the signature is over a particular transaction height or time; it signs whatever the transaction carries.