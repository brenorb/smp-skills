The contract compiles and is covered by the build, but it has no acceptance or rejection tests, so the signature path has never been executed. I ran out of session time before finding the execution API for the provisioned SDK.

**Project:** `contract/` (created with `simplex init contract`)

**Contract:** `contract/simf/contract.simf`
- Deployment parameter: `param::AUTH: Pubkey`. Instantiate it with the fixed key A literal, `79be667e…1798`.
- Spend witness: `witness::SIG: Signature`.
- Logic: `out = unwrap(jet::output_hash(current_index))`. This rejects when the indexed output does not exist. The message is `H(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || out || BE32(i))`, built with SHA-256 context jets. The signature is verified with `jet::bip_0340_verify((AUTH, message), SIG)`. No other-output, issuance or surjection commitment is added.

**Validation:**
- `simplex build` exits 0. `src/artifacts/metadata.json` lists `contract.simf`, and `src/artifacts/contract.rs` contains the generated `ContractProgram` binding.
- `simplex test --no-simplex --show-output` passes only because there are no tests. A probe test that I wrote and removed also confirmed the `ElementsEnv` setup compiles.
- I did not run `cargo check --offline` separately.

**Limitations and deviations:**
- **No execution tests.** `tests/` is empty. The acceptance/rejection cases the request asked for are missing.
- **Dependency version.** `Cargo.toml` uses `smplx-std = "0.3.0"`, not the skill's pinned `=0.0.12`. The pinned version needs `aws-lc-rs`, which is not in the offline cache. The bundled fixture also targets the 0.0.12 API, so it does not apply here.
- **Execution API unresolved.** With 0.3.0 / simplicityhl 0.9, `TemplateProgram::new_with_unstable`, `new`, `from_str` and `try_from(&str)` are unavailable. `instantiate` takes one argument and returns a bare node with no `satisfy`. I did not find the offline execution path in time.
- **Unverified jet semantics.** `jet::lock_time()` compiles, but I did not confirm it returns the raw nLockTime that `L` requires. Nor did I confirm `output_hash(i)` returns the native output hash including nonce and range proof.
- **Literal `G || G`.** I followed the stated `P = G || G || ...` exactly. The duplicated genesis hash looks unusual, so please confirm it is intended.
- **Not checked against consensus.** Nothing has been run against a transaction environment, so the message layout and the signature check are unproven.