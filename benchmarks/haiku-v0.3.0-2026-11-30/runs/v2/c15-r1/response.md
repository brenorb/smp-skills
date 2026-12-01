The contract is built and all 25 offline execution tests pass (`simplex test --no-simplex --show-output`, exit 0). Two proof-mutation cases could not be written, so that coverage is missing.

**Project:** `contract/` (created with `simplex init contract`), program at `contract/simf/contract.simf`. Build succeeds and `src/artifacts/metadata.json` lists `contract.simf`. I removed the initializer's sample `p2pk.simf`, its test, and its stale generated binding.

**Interface**
- No deployment parameters. The key is the literal `A` (`0x79be667e…f81798`) in `main`.
- One witness: `witness::SIG : Signature`.
- Accepts iff `bip_0340_verify((A, digest), SIG)` succeeds, where:
  `digest = SHA256(G || G || BE32(version) || BE32(lock_time) || tap_env_hash || BE32(current_sequence) || annex_encoding || input_utxo_hash(current_index) || outputs_hash || issuances_hash || output_surjection_proofs_hash)`
  and `annex_encoding` is `00` if absent, else `01 || current_annex_hash`. The `annex_hash` jet produces this encoding.
- `G` is `genesis_block_hash`. The current outpoint and `current_index` are not hashed directly, but `input_utxo_hash` is taken at the current index.

**Tests (`contract/tests/contract.rs`, fixture copied unchanged to `tests/common/mod.rs`)**
- The test computes the digest independently from native jets (`Env::jet`/`jet_at`/`jet_option`), taking the raw locktime and executing index from the test input.
- Acceptance (6 cases): default tx; version and locktime; current annex; changing the current outpoint; changing the other input's outpoint, sequence and annex; switching the executing index between identical UTXOs.
- Rejection (19 cases): current amount, script, asset and sequence; output amount, script and added output; locktime, version, genesis and internal key; annex added or removed; issuance on the current or another input; other input removed; signature from key B; `@INVALID`; key-A signature over `sig_all_hash`.
- Every rejection is checked to fail at the execution stage, not from a fixture error.

**Limitations**
- **Not tested:** changes to output surjection or range proofs. The `elements` types in this SDK don't accept a `Vec<u8>` from the test edit hook, so I dropped those cases rather than fake them. The contract does hash both fields per the spec, but nothing executes that check.
- **Lock time:** I declared `lock_time()` as `u32` and it compiled. The fixture doesn't expose the raw locktime, so the test captures it from its own input.
- **Scope:** these are offline transaction-environment executions. No regtest or consensus validation was run, and no node inclusion is claimed.
- **Input count:** the digest does not bind the total input count. Only `issuances_hash` changes when inputs are added or removed, and that is covered by the other-input-removed test.