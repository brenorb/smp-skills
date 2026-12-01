Both tests pass on the local regtest: `simplex test --show-output` reports `2 tests run: 2 passed, 0 skipped`.

**What I did in `/private/tmp/claude-501/-Users-brenorb-code-PROJECTS-BLOCKSTREAM-smp-skills/63e87847-b175-4ea0-ab77-53f4a0cce17b/scratchpad/bench/runs/accept-v3/p2pk-r1/p2pk`:**

- **Project:** `simplex init p2pk`, then `simplex build`, which succeeded. The contract is the generated `simf/p2pk.simf`, which checks a BIP340 signature over `sig_all_hash` against `PUBLIC_KEY`. I did not change it.
- **Dummy test:** replaced `tests/p2pk_test.rs`, which had the `todo!()` stub, with two regtest tests built on the skill's fund-and-spend flow.
  - `owner_spends`: funds the P2PK output to the default signer's key, checks that exactly one UTXO sits at the script, spends it with the owner's signature, and checks that the script is empty afterwards. PASS.
  - `other_key_cannot_spend`: funds an output locked to a random signer's key, then tries to spend it with the default signer. The spend fails with an error containing "did not execute", meaning the program rejected it. Funding is part of the test, so a failure to fund would not pass as a rejection. PASS.
- **Cargo.toml:** added `anyhow = "1"` under `[dev-dependencies]` by editing the file directly, since I could not run `cargo add`. It resolved and compiled.

`skill/` and `toolbox/` were not touched.