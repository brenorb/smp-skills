The contract compiles, but I did not get any execution tests running, so the policy's acceptance and rejection behavior is unverified.

**Project:** `contract/` in the run directory, created with `simplex init contract`.

**Interface**
- Program: `contract/simf/contract.simf`. Key A is hardcoded as a literal, so there are no deployment parameters.
- Witness: `SIG: Signature` (64-byte BIP340 signature).
- Check: `jet::bip_0340_verify((A, M), SIG)`, where `M = H(P || BE32(current_sequence) || annex_encoding || input_utxo_hash(i) || outputs_hash || issuances_hash || output_surjection_proofs_hash)` and `P = G || G || BE32(V) || BE32(L) || E`.
- Everything in `M` comes from jets (`genesis_block_hash`, `version`, `tx_lock_time`, `tap_env_hash`, `current_sequence`, `current_index`, `current_annex_hash`, `input_utxo_hash`, `outputs_hash`, `issuances_hash`, `output_surjection_proofs_hash`). No outpoint or index bytes are included beyond `input_utxo_hash(i)`. The witness supplies only the signature.

**Validation**
- `simplex build` succeeded. `src/artifacts/metadata.json` covers `contract.simf` (CMR `08eb1a3e…a6e6` with default arguments).
- `simplex test --no-simplex --show-output` runs **0 tests**. I removed the earlier fixture-based harness because it did not compile. Its drafts are in `contract/draft/*.txt`, which are not compiled.

**Why execution tests are missing**
- The installed CLI is Simplex 0.3.0 (SimplicityHL 0.9.0). The skill documents 0.0.12, and the skill's fixture API does not match 0.9.0. I did not find the replacement APIs for building a transaction environment, satisfying witnesses, or running the program.
- Even with a working harness, acceptance needs a BIP340 signature over `M`. Computing `M` in Rust requires the native `outputs_hash`, `issuances_hash`, and related values, and I could not get those without dependency sources, which the task forbids.

**Choices and limitations**
- The request says `P = G || G || …`. I implemented it literally, which repeats `G`. Please confirm that is intended.
- `current_annex_hash` and `input_utxo_hash` return `Option`. The annex uses `00`/`01||hash` from the `Option`. `input_utxo_hash(current_index)` is wrapped in `unwrap`, so a missing UTXO rejects.
- `BE32` for the sequence, version and lock time assumes `sha_256_ctx_8_add_4` hashes a `u32` big-endian. This is not verified by a test.
- The fixed key is A (`0x79be…1798`).
- Nothing about signature counts, timelocks, outputs or fees is enforced, as the request specifies.

**Next step:** point me at the SimplicityHL 0.9 execution API, or a test-harness example for this SDK version. Then I can write the acceptance and rejection tests, covering wrong-message, invalid, and absent signatures, plus annex and issuance changes.