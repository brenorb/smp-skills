The contract builds and the 5 offline execution tests pass, but none of them shows that a valid signature is accepted. Acceptance is unverified.

**Project:** `contract/` (created with `simplex init contract`). The sample `p2pk.simf` and its dummy test were removed.

**Interface**
- Source: `contract/simf/contract.simf`, entry `fn main()`.
- Deployment parameters: none. Key A is a literal `Pubkey`.
- Witness: `SIG: Signature`, a 64-byte BIP340 signature.
- Check: `jet::bip_0340_verify((A, digest), SIG)`, where `digest = H(P || BE32(current_sequence) || annex_encoding || outputs_hash || issuances_hash || output_surjection_proofs_hash)` and `P = G || G || BE32(V) || BE32(L) || E`.
- Jets used: `genesis_block_hash`, `tap_env_hash`, `version`, `lock_time`, `current_sequence`, `current_annex_hash`, `outputs_hash`, `issuances_hash`, `output_surjection_proofs_hash`. The current outpoint and UTXO hash are not read.
- Annex encoding: `00` when absent, `01 || annex_hash` when present.

**Validation**
- `simplex build` succeeded, and `src/artifacts/metadata.json` lists `contract.simf` with a CMR.
- `simplex test --no-simplex --show-output`: 5 of 5 passed. The tests cover:
  - the fixture key 1 equals key A;
  - a valid key A signature over the generic `sig_all` digest is rejected;
  - a signature by another key is rejected;
  - a zero signature is rejected;
  - a missing witness fails at satisfaction.

**Limitations**
- **No positive acceptance test.** I tried to get the policy digest natively with a probe program, but `main` must return unit, so the probe could not return the value. Without the digest I cannot sign it, so I dropped that route. Consequently:
  - The valid-signature path is unexecuted.
  - The "outpoint/UTXO change keeps the signature valid" and "changed output/sequence/locktime/version rejects" properties are untested.
  - The rejection tests would pass for any wrong digest chain, so they do not validate the digest.
- **Unverified jet semantics.** The `BE32` encodings use `sha_256_ctx_8_add_4`, which I assumed is big-endian. The digest chain was only compile-checked.
- **Spec ambiguity.** C15 defines `P = G || G || ...`, with `G` twice. I implemented it literally. If that is a typo, delete one `G` line in `contract.simf`.
- **Not run.** `cargo check --offline` was not run, because only the `simplex` CLI was permitted. `simplex test` did compile the generated bindings and the test crate.
- **Annex not exercised.** The annex-present branch is implemented but not tested.