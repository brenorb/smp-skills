The contract compiles and the five rejection tests pass, but I could not build any acceptance test. The positive path, where key A's valid signature is accepted, is unverified.

**Project:** `contract/` (created with `simplex init contract`)
- `simf/contract.simf`: the spending program. `simplex build` exits 0 and `src/artifacts/metadata.json` lists `contract.simf` with a CMR.
- `Simplex.toml`: `[build]` set per the skill (`simf/`, `*.simf`, `src/artifacts`), plus a `[test]` section.
- I removed the initializer's sample `p2pk.simf` and dummy `p2pk_test.rs`.
- `tests/common/mod.rs` is a copy of the fixture. My tests do not use it, because the fixture signs `sig_all_hash` and this policy signs a custom digest.

**Interface**
- Deployment parameter `AUTH_KEY: Pubkey`, set to key A at instantiation. The offline tests use A (`79be…1798`).
- Spend witness `SIG: Signature`.
- Logic: `output_hash(i)` must exist (`unwrap`), then `bip_0340_verify((AUTH_KEY, msg), SIG)`. Here `msg = H(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || output_hash(i) || BE32(i))`, computed with `sha_256_ctx_8_add_32/add_4`.
- No other-output, issuance or surjection commitment is included.

**Validation (`simplex test --no-simplex --show-output`)**
- 5 passed, 0 failed.
- `rejects_all_zero_signature`, `rejects_signature_by_other_key`, and `rejects_valid_signature_over_wrong_digest` check that a valid-looking signature over the wrong digest is rejected.
- `rejects_when_indexed_output_is_absent` only shows that the spend is rejected. Its signature is also wrong, so it cannot isolate the missing-output check.
- `key_a_is_secret_one_x_only` confirms the test key matches literal A.

**Limitations and gaps**
- **No acceptance test.** The offline harness cannot read the native `genesis`, `tap_env_hash`, `inputs_hash`, `input_utxos_hash` or `output_hash` values. The `ElementsEnv` has no accessors for them, `main` cannot return a value, and `u256` cannot be destructured. So I cannot sign the exact message.
- **Not tested:** the message formula, output-value/script/nonce sensitivity, other-output independence, lock time, version, sequence, and surjection-proof exclusion. The message is only compiled, not checked against a known value.
- **Spec question:** you wrote `P = G || G || …`, and I implemented it literally with `G` twice. If you meant one `G`, delete one `add_32(genesis)` line in `output_message`.
- **Not run:** `cargo check --offline` was not run directly, since the rules forbid direct Cargo. `simplex test` compiled the generated bindings.