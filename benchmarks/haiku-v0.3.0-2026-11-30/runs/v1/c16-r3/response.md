The contract compiles and the six offline rejection tests pass. The positive acceptance path is not verified, because the test layer cannot compute the native component hashes this digest needs.

**Files** (in `contract/`)
- `simf/contract.simf`: the spending program. `p2pk.simf` and `tests/p2pk_test.rs` were removed as scaffolding.
- `tests/common/mod.rs`: copy of the bundled fixture, unchanged.
- `tests/contract.rs`: six rejection tests.
- `Cargo.toml`: added `[dev-dependencies] hex = "0.4"` for the fixture.

**Interface**
- No deployment parameters. Key A is a literal inside `main`, because `const` is not valid SimplicityHL in this version.
- One witness: `witness::SIG: Signature` (64-byte BIP340 signature).
- The digest is `H(P || BE32(current_sequence) || annex_encoding || outputs_hash || issuances_hash || output_surjection_proofs_hash)`, with `P = G || G || BE32(version) || BE32(lock_time) || E`. `G` is `genesis_block_hash`, `E` is `tap_env_hash`, and `annex_encoding` is `00` or `01 || current_annex_hash`. There are no outpoint, UTXO-hash or current-index bytes.
- It verifies with `jet::bip_0340_verify((A, digest), sig)`.
- `simplex build` exits 0 and `src/artifacts/metadata.json` lists `contract.simf`, so coverage is confirmed.

**Validation** (`simplex test --no-simplex --show-output`: 6 passed, 0 failed)
- Key A's signature over the standard `sig_all_hash` is rejected, across six transaction shapes (locktime, sequences, version, extra input, output mutation).
- `@INVALID` is rejected, and `@SIG2`/`@SIG3` (other keys) are rejected.
- A missing witness fails at satisfaction, and a malformed witness fails at parsing.

**Limitations**
- **No positive acceptance test.** The only native hook the Rust test layer exposes is `sighash_all`. Other components (`outputs_hash`, `issuances_hash`, `output_surjection_proofs_hash`, `tap_env_hash`, ...) are not reachable, and a `main` returning a value is rejected (`MainNoOutput`). I did not write a Rust reimplementation of those hashes because it could not be checked against native values. The contract's acceptance path is therefore unexecuted.
- The rejection tests show that the standard signature is not accepted, but they do not prove the reduced digest is computed correctly.
- I followed the spec literally with `P = G || G || ...`. The duplicated `G` looks unusual and should be confirmed.
- `cargo check --offline` was not run, since direct Cargo is not permitted here. The test run compiled the generated bindings.
- Chain inclusion and consensus validation were not tested.