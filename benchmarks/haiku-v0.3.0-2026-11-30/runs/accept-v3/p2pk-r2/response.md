Both tests pass on the local regtest with `simplex test`. The dummy test is gone.

**Project:** `p2pk-r2/p2pk`, created with `simplex init p2pk`. `simplex build` succeeded and generated `src/artifacts/p2pk.rs`. I kept the sample contract unchanged: `bip_0340_verify((PUBLIC_KEY, sig_all_hash), SIGNATURE)`.

**Tests** (`tests/p2pk_test.rs`, replacing the `todo!()` dummy):
- `owner_spends`: funds the script with 10,000 sats for the default signer's key, then spends it with that key's signature. It checks that the script held one UTXO before the spend and none after.
- `other_key_cannot_spend`: funds the script for a random key, then tries to spend it with the default signer. The spend fails with an error containing "did not execute", which I checked in the test, so the failure is from program execution.

**Result:** `simplex test --show-output` exited 0, with 2 tests run and 2 passed.

**Change beyond the test file:** I added `anyhow = "1"` under `[dev-dependencies]` in `Cargo.toml`, because the test helper returns `anyhow::Result`. Nothing else was edited, and `skill/` and `toolbox/` were not touched.