The contract compiles and 6 offline execution tests pass, but none of them shows a correctly signed spend being accepted. That is the main gap.

**Project:** `contract/` (created with `simplex init contract`). `simplex build` succeeded and generated `src/artifacts/contract.rs` and `metadata.json` with the `contract.simf` entry. I removed the scaffolded `p2pk.simf` and dummy test.

**Interface** (`simf/contract.simf`)
- Deployment parameter: `param::AUTH_KEY: Pubkey`. The tests instantiate it with A (`0x79be…1798`).
- Witness: `witness::AUTH_SIG: Signature` (64 bytes).
- Digest: `H(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || output_hash(i) || BE32(i))`. It uses `genesis_block_hash`, `version`, `lock_time`, `tap_env_hash`, `inputs_hash`, `input_utxos_hash`, `current_index`, and `output_hash(i)`, where `output_hash(i)` is unwrapped so a missing output rejects. It verifies with `jet::bip_0340_verify((AUTH_KEY, digest), AUTH_SIG)`.
- No other-output, issuance, or surjection commitment is included.
- The digest uses the native jet names that the compiler accepted. The 4-byte `BE32` fields use `sha_256_ctx_8_add_4`.

**Validation run:** `simplex test --no-simplex --show-output`: 6/6 passed.
- `key_a_is_secret_one`: confirms the test key for secret 1 has x-only key A.
- `rejects_all_zero_signature`
- `rejects_ordinary_sighash_all_signature_by_key_a`
- `rejects_signature_by_other_key`
- `rejects_signature_over_unrelated_message`
- `rejects_when_indexed_output_is_missing`

The rejection tests assert the failure is in execution, not satisfaction.

**Limitations**
- **No acceptance test.** A valid signature needs the native values of the digest (`tap_env_hash`, `inputs_hash`, `input_utxos_hash`, `output_hash`). The SDK's `ElementsEnv` does not expose them as methods. My probe approach failed because SimplicityHL rejects a non-unit `main`. So I could not verify that the digest is computed correctly, and I could not show that the intended key-A spend is accepted.
- **Binding checks are untested.** The per-field rejections (output value/nonce/range proof, other-output independence, version, locktime, sequence, input count, utxo value, tap key, input index) were written and then removed because they depended on the acceptance path. They are not in the suite.
- **Missing-output test is weak.** It passes a zero signature, so it may reject for the signature failure rather than the missing output.
- **`cargo check --offline` was not run.** It is a direct Cargo command, which the instructions forbid. The generated bindings compiled as part of `simplex test`.
- I did not use the bundled test fixture. Its signing path covers only the native `sig_all` digest, so I wrote the test harness directly.