The contract compiles and instantiates with key A, but I could not run any acceptance or rejection execution tests, so the policy is unverified at runtime.

**What exists** (in `contract/`, created with `simplex init contract`)
- `simf/contract.simf`: the spending program. It is the only source in the build, and `simplex build` covers it in `src/artifacts/metadata.json` and generates `src/artifacts/contract.rs`. I removed the scaffold `p2pk.simf`, its test, and its artifact.
- `tests/contract.rs`: one test, `contract_program_instantiates_with_key_a`, which instantiates the generated `ContractProgram` with key A and asserts a non-zero CMR. It passes under `simplex test --no-simplex --show-output`. It checks compilation and instantiation only.

**Interface**
- Deployment parameter: `param::PUBLIC_KEY: Pubkey`, set to key A at instantiation (`ContractArguments { public_key: … }`).
- Spend witness: `witness::SIGNATURE: Signature` (one 64-byte BIP340 signature). There are no other witnesses.
- Message: `H(P || input_hash(i) || input_utxo_hash(i) || outputs_hash || issuances_hash || output_surjection_proofs_hash)`, with `i = current_index()`, `P = G || G || BE32(V) || BE32(L) || E`, `G = genesis_block_hash`, `V = version`, `L = lock_time`, `E = tap_env_hash`. It is computed with the `sha_256_ctx_8_*` jets, and the signature is checked with `jet::bip_0340_verify((key, message), sig)`.
- The prefix is built in the form you wrote, so `G` appears twice. I followed that literally; if a single `G` was intended, the prefix construction in `contract.simf` needs one line removed.
- Consequences of the commitment set are as you described: adding an input changes `issuances_hash` and invalidates the signature, and no unconditional input addition is promised.

**Validation performed**
- `simplex build`: success, with `contract.simf` present in the metadata.
- Compiler probes confirmed every jet used exists with the expected types.
- `simplex test --no-simplex --show-output`: 1 test passed.

**Not done / limitations**
- **No acceptance/rejection execution tests.** The Simplex 0.3.0 CLI has no constructor for `TemplateProgram` or satisfy/execute methods on `Program` that I could find through compiler probes. The bundled fixture targets the 0.0.12 API and does not compile against this CLI. Without execution I cannot show that a correct signature over the message is accepted, or that a wrong signature, altered transaction, or changed input set is rejected.
- **Version mismatch.** The skill documents Simplex 0.0.12 and `smplx-std =0.0.12`. The installed CLI is 0.3.0, and `simplex init` generated `smplx-std = "0.3.0"`, which I kept.
- **`cargo check --offline` not run.** You restricted direct Cargo, so only the `simplex test` path was used.