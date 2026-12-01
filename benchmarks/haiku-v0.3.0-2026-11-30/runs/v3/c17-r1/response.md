The contract is built and all 22 offline execution tests pass.

**Project:** `contract/` (created with `simplex init contract`). Build output is in `src/artifacts/metadata.json` (CMR `5065ffa1…cf7a`).

**Interface**
- No deployment parameters. Key A is a literal in the program: `0x79be667e…1798`.
- One witness: `SIG: Signature` (64-byte BIP340 signature).
- The program computes `digest = H(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || BE32(i))`, where `G = genesis_block_hash`, `V = version`, `L = lock_time` (raw), `E = tap_env_hash`, `i = current_index`. It then runs `jet::bip_0340_verify((A, digest), SIG)`.
- The digest has no output, issuance or surjection-proof terms. `G` appears twice, as the request specifies.

**Validation** (`simplex test --no-simplex --show-output`: 22 run, 22 passed)
- Acceptance: the default spend, a locktime spend, a spend executing at input index 1, and changes to outputs, issuances and input `script_sig` that the digest does not cover.
- Rejection of invalid or wrong authorization: a signature from another key, `@INVALID`, a signature over `sig_all_hash` instead of the digest, and a missing witness (which fails at satisfaction).
- Rejection when each committed field changes after signing: input count, outpoint, sequence, annex, UTXO amount/asset/script, version, raw locktime, genesis, tap environment (internal key), executing index, and a second input's data.
- Rejection when the digest layout deviates: an extra `outputs_hash` term, or swapped input hashes.
- Each rejection is checked to fail at the `execution` stage, not from a fixture error.

**Limitations**
- The test keys are the fixture's secrets 1–8. The request's keys B and C are not used as signers. Key B appears only as an alternative internal key.
- The `lock_time` jet type was inferred from compilation (`u32`). The `Lock` type is not documented in the skill references.
- Tests run offline only. I did not run regtest or chain-consensus checks. Execution tests do not establish node inclusion.
- The contract does not check output, fee, asset or height policy, as the request asks.
- Scaffolding `simf/p2pk.simf` and `tests/p2pk_test.rs` were removed. `tests/common/mod.rs` is the fixture copied unchanged. `Cargo.toml` gained `hex = "0.4"` under `[dev-dependencies]`.