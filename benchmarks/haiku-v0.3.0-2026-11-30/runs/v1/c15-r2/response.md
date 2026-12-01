The contract builds, but I could not validate signature acceptance, so the policy is only partly tested.

**Project:** `contract/` (created with `simplex init contract`, Simplex 0.3.0). The program is `contract/simf/contract.simf`. `simplex build` succeeds, and `src/artifacts/metadata.json` lists `contract.simf` with its generated `ContractProgram` binding. I removed the scaffold `p2pk` files.

**Interface**
- No deployment parameters. Key A is the literal `0x79be667e…1798` in the program.
- One spender witness, `SIG: Signature` (64-byte BIP340).
- Accepts iff `bip_0340_verify((A, M), SIG)` holds, where `M = H(G || G || BE32(V) || BE32(L) || E || BE32(seq) || annex_enc || input_utxo_hash(i) || outputs_hash || issuances_hash || output_surjection_proofs_hash)`.
- `annex_enc` is `00` when absent, or `01 || current_annex_hash` when present. `i` is `current_index`, and no outpoint bytes are hashed.
- Jets used: `genesis_block_hash`, `version`, `lock_time`, `tap_env_hash`, `current_sequence`, `current_annex_hash`, `current_index`, `input_utxo_hash`, `outputs_hash`, `issuances_hash`, `output_surjection_proofs_hash`, and the `sha_256_ctx_8_*` jets.
- I read `G || G` literally, as the genesis hash twice. That looks possibly unintended, so please confirm it.
- The signature gate imposes no output, fee, or time constraints.

**Validation**
- `simplex test --no-simplex --show-output --no-fail-fast`: 5 of 5 pass. They cover the key-A literal, zero signature, a signature from key B, a key-A signature over an unrelated message, and a malformed witness. All rejections are at execution, except the malformed witness, which fails at parsing.

**Limitations**
- **No acceptance test.** I tried to recover the exact digest by executing a probe in the same environment, but SimplicityHL 0.9 has no `lt_256` jet and no way to split a `u256`, so I could not read the digest. Without it I cannot sign a valid message. I dropped the probe and the environment-variation tests rather than assert unverified results. The digest's correctness rests on reading the code, not on a passing test.
- I did not run `cargo check` directly, since the rules forbid direct Cargo. The test compile covered the generated bindings.
- I could not verify the annex hash or tap-env semantics in this environment.