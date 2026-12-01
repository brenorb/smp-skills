The contract compiles and the executable tests that can run here pass (4 passed). The main acceptance test does not run, so the signature path is not validated.

**Project:** `contract/` (created with `simplex init contract`). Scaffolding removed: `simf/p2pk.simf` and `tests/p2pk_test.rs`. `Simplex.toml` sets `src_dir = "./simf"` and `out_dir = "./src/artifacts"`.

**Interface**
- `param::KEY: Pubkey`: fixed at deployment. Use A = `79be667e…1798`.
- `witness::SIGNATURE: Signature`: one 64-byte BIP340 signature.
- Check: `jet::bip_0340_verify((KEY, H(P || input_hash(i) || input_utxo_hash(i) || outputs_hash || issuances_hash || output_surjection_proofs_hash)), SIGNATURE)`.
- `P = G || G || BE32(V) || BE32(L) || E`, with G, V, L, E from `genesis_block_hash`, `version`, `lock_time` and `tap_env_hash`, and `i` from `current_index`. Every field comes from the environment, not a witness.
- `input_hash` and `input_utxo_hash` return `Option`, so they are unwrapped. The digest is built with the `sha_256_ctx_8_*` jets, using `add_4` for the two BE32 fields.
- There is no explicit index and no other-input hash. Because `issuances_hash` covers every input, adding an input can invalidate the signature. I did not promise otherwise.

**Validation**
- `simplex build`: succeeds. `metadata.json` lists `contract.simf`, and `src/artifacts/contract.rs` is generated.
- `simplex test --no-simplex --show-output`: 4 passed, 7 skipped (`#[ignore]`).
  - Passing: rejects a zero signature (execution failure), rejects malformed signature encoding (witness-parsing), rejects a missing witness (satisfaction), and rejects a valid signature over the native `sig_all_hash` (execution failure).
- `cargo check --offline` was not run separately. The bindings were compiled as part of the test build.

**Limitations**
- **No positive test runs.** The custom digest cannot be read out of execution: SimplicityHL rejects a `main` that returns a value (`MainNoOutput`), so my probe approach failed. Without a digest I cannot produce a valid signature, so I could not check acceptance, wrong-key, output-change, added-input, sequence, locktime or version tests. These are `#[ignore]`d with the reason in `tests/contract.rs`.
- The rejection tests that pass would also pass if the contract rejected everything. They show the gate rejects bad input, not that it accepts good input.
- I did not verify the byte encodings of the digest against the native jets. `add_4` is assumed to serialise `u32` as big-endian bytes.
- The generic fixture was not copied: it signs only the native sighash, so `tests/contract.rs` has its own environment and signing code.
- Test key A is secret 1, which matches the fixture's `@PK1`.