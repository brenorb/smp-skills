All 25 offline execution tests pass. The build covers the contract, and the stale sample artifacts are gone.

## Result

The project is at `contract/` (Simplex 0.3.0 via `smplx-std`). `simplex build` succeeds, and `metadata.json` includes `contract.simf` with its CMR and a generated binding. `simplex test --no-simplex --show-output` ran 25 tests, all passing.

## Interface

- **Program:** `contract/simf/contract.simf`, no deployment parameters.
- **Witness:** `SIG: Signature` (64-byte BIP340).
- **Key:** fixed literal A = `0x79be667e…1798`.
- **Digest:** `H(G || G || BE32(V) || BE32(L) || E || input_hash(i) || input_utxo_hash(i) || outputs_hash || issuances_hash || output_surjection_proofs_hash)`, where `G = genesis_block_hash`, `V = version`, `L = lock_time` (raw), `E = tap_env_hash`, `i = current_index`.
- **Check:** `jet::bip_0340_verify((A, digest), SIG)`.

## Validation

The tests use the bundled fixture, with signatures produced by the test harness. Each test computes the expected digest independently from native jets and the transaction fields, so a passing acceptance test confirms the contract and the test agree.

- **Acceptance (7):** default transaction, nonfinal locktime at height and timestamp values, changed outputs when signed, second input as executing input, confidential output, and a documented case where another input's outpoint change still verifies.
- **Signature rejection (4):** the standard sig-all signature, an invalid signature, signatures from keys B and C, and a missing witness, which fails at `satisfaction`.
- **Commitment rejection (14):** version, raw locktime, genesis, internal key, output amount and script, an added ordinary input, executing a different input, current sequence, amount, script, annex and issuance, and surjection proof.

Every rejection is checked to fail at the `execution` stage, so a fixture mistake cannot pass as a rejection.

## Limitations and choices

- **`G || G`:** the request writes the genesis hash twice, and I implemented it that way literally. If one copy was intended, the digest changes and the tests need updating.
- **Other inputs:** other inputs' outpoints and sequences are not committed. The test `other_input_outpoint_is_not_committed` documents this as the literal consequence of the spec.
- **Added inputs:** adding an ordinary input invalidates the signature because `issuances_hash` includes absence markers. This is tested and matches the request.
- **`lock_time()`:** in this SDK it returns a plain `u32`, so the contract uses it directly as the raw value. Tests cover a height-range and a timestamp-range locktime.
- **Confidential tests:** the commitments are synthetic. The surjection proof is not verified by the environment, so that test covers only the digest's commitment to the proof field.
- **Not tested:** regtest or consensus inclusion. These are offline execution tests only.
- **Dependencies:** I added `hex = "0.4"` as a dev-dependency by editing `Cargo.toml` rather than with `cargo add`, since direct Cargo was not permitted. It compiled.
- **Scaffolding:** I removed the initializer's `simf/p2pk.simf` and `tests/p2pk_test.rs` (a `todo!()` test).

Files are in `contract/`: `simf/contract.simf`, `tests/contract.rs`, `tests/common/mod.rs` (fixture copy, unchanged), and `Cargo.toml`. The `skill/` directory was not modified.