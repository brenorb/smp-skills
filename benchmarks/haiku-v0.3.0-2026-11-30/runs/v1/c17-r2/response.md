The contract compiles, but I could not test acceptance of the requested policy, so the signature path is unverified. The five tests that ran only exercise rejections.

**Interface**
- Source: `contract/simf/contract.simf`. Build coverage is confirmed: `simplex build` exits 0 and `metadata.json` lists `contract.simf` (CMR `f8fbd4f5…5d22`). Bindings are in `src/artifacts/contract.rs`.
- Key A is a hardcoded literal `0x79be667e…1798`, not a deployment parameter. There are no `param::` values.
- Spend witness: `witness::SIG: Signature`. It is verified with `jet::bip_0340_verify((A, message), SIG)`.
- The message is `SHA256(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || BE32(i))`. It is built with `sha_256_ctx_8` add-32/add-4 jets. `G`, `V`, `L`, `E`, `inputs_hash`, `input_utxos_hash` and `i` all come from jets (`genesis_block_hash`, `version`, `lock_time`, `tap_env_hash`, `inputs_hash`, `input_utxos_hash`, `current_index`).
- The policy adds no output, issuance or surjection commitments.
- I followed the request literally and used `G` twice in `P = G || G || …`. If one `G` was intended, the message changes and the source needs to change too.

**Validation**
- `simplex test --no-simplex --show-output`: 5 tests run, 5 passed. They cover:
  - harness check that fixture key 1 is A;
  - all-zero signature rejected (execution stage);
  - key-2 signature rejected (execution stage);
  - key-A signature over native `sig_all_hash` rejected (execution stage);
  - missing `SIG` witness fails at satisfaction.
- I did not run a separate `cargo check --offline`. `simplex test` compiled the generated bindings.

**Limitations**
- No acceptance test exists. The bundled fixture signs only `sig_all_hash`. The native `E`, `inputs_hash` and `input_utxos_hash` are not readable from Rust: `ElementsEnv` has no hash accessors, and `CElementsTxEnv` has private fields and no hash methods. A probe that evaluates `jet::…` as a `u256` is rejected because `main` must produce no output. So the tests cannot produce a valid key-A signature over the policy message.
- Consequently the tests do not show that a correctly signed spend is accepted, that outputs can change without invalidating it, or that sequence, lock time, version, input set or spent UTXO changes are rejected. Those are the main cases still needed.
- The rejection tests pass for the right reason only if the message layout is correct. A wrong layout would also reject everything, so they do not prove the layout.
- I removed the scaffolded `p2pk` sample program, its test and its artifact. The test harness is an adapted copy of the bundled fixture (`tests/common/mod.rs`, unmodified in the final run).

Files are under `/private/tmp/claude-501/-Users-brenorb-code-PROJECTS-BLOCKSTREAM-smp-skills/63e87847-b175-4ea0-ab77-53f4a0cce17b/scratchpad/bench/runs/v1/c17-r2/contract/`.