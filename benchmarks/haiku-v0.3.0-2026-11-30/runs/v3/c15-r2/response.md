The contract builds and all 25 offline execution tests pass on the first run.

## Result

The project is at `contract/` (created with `simplex init contract`). The program is `contract/simf/contract.simf`, and `simplex build` generated `src/artifacts/contract.rs` and `metadata.json` with CMR `beacd1a7…d05d`. The CMR is for a program with no deployment parameters.

## Interface

- **Parameters:** none. Key A is the literal `0x79be667e…1798` in the source.
- **Witness:** `SIG: Signature` (64-byte BIP340 signature).
- **Check:** `jet::bip_0340_verify((A, digest), SIG)`, where
  `digest = H(G || G || BE32(version) || BE32(lock_time) || tap_env_hash || BE32(current_sequence) || annex_enc || input_utxo_hash(current_index) || outputs_hash || issuances_hash || output_surjection_proofs_hash)`.
  - `annex_enc` is `00` when absent and `01 || current_annex_hash` when present.
  - No outpoint or index bytes are hashed.

## Validation

`simplex test --no-simplex --show-output`: **25 tests run, 25 passed, 0 skipped.** The tests are in `contract/tests/contract.rs`, using the unchanged fixture at `tests/common/mod.rs`.

- **Acceptance:**
  - key A signs the digest;
  - an annex is present;
  - the current outpoint changes;
  - another input's outpoint and UTXO change;
  - the same signature is reused on an identical input at another index;
  - each index selects its own UTXO.
- **Rejection:** key B's signature, `@INVALID`, a `sig_all_hash` signature, a signature over another message, and a missing witness (stops at satisfaction).
- **Commitment changes that must reject:** sequence, raw lock time, version, genesis hash, internal key (via E), current UTXO amount and script, outputs, surjection proof, issuance, an added input (via `issuances_hash`), and annex added or changed.

The expected digest in the tests is computed from native jets and the transaction fields, not from the contract. The acceptance tests confirm the two match.

## Limitations

- Execution was tested only in the fixture's offline transaction environment. Nothing was run on regtest or checked for blockchain consensus.
- The surjection-proof test checks that the hash changes. The fixture does not verify proofs.
- Range-proof and reissuance-specific cases are not tested separately. Range proofs are covered only through `outputs_hash`.
- The `Lock` type returned by `jet::lock_time()` compiled as `u32`. I did not separately check that it equals the raw consensus lock time in every case.

## Changes outside the spec

- Removed the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs`.
- Added `[dev-dependencies] hex = "0.4"` to `Cargo.toml`, which the fixture requires.