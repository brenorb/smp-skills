The contract is built and all 8 offline execution tests pass. The policy is in `contract/simf/contract.simf`.

**Interface**
- No deployment parameters. The expected hash is a source literal: `0x132f39a98c31baaddba6525f5d43f2954472097fa15265f45130bfdb70e51def`.
- Witnesses: `PUBLIC_KEY: Pubkey` (32-byte x-only key) and `SIGNATURE: Signature` (64 bytes).
- Logic: SHA-256 the 32 raw key bytes, assert equality with the literal, then `jet::bip_0340_verify((pk, jet::sig_all_hash()), sig)`.
- No timelock, output, or signature-count constraints. Locktime, sequence, and version are not checked (a test confirms this).

**Validation**
- `simplex build` exited 0. `metadata.json` lists `contract.simf`, and `src/artifacts/contract.rs` was generated.
- `simplex test --no-simplex --show-output`: 8 passed, 0 failed.
  - Acceptance: matching key `PK1` with a valid signature over the transaction digest; the same spend with a different locktime, sequence, and version.
  - Rejection, each asserted at the `execution` stage: a valid signature from `PK2`, whose hash is verified to differ (wrong hash); an invalid signature from the matching key; `PK1` with `PK2`'s signature; a signature over a transaction mutated after signing.
  - Malformed key (1 byte) rejected at witness-parsing or satisfaction.
  - Fixture check: `PK1` hashes to the requested literal, and `PK2`–`PK8` do not.

**Limitations**
- I did not run `cargo check --offline` separately; the test run compiled the generated bindings, but the skill's separate check was not run because direct Cargo was not permitted.
- The tests run in the offline fixture environment with a synthetic transaction. They do not check chain inclusion or consensus.
- Spend-time checks are against this single transaction shape. The fixture uses one input with fixed UTXO data and no outputs' script constraints.

**Project files**
- `contract/simf/contract.simf`: the spending program.
- `contract/tests/contract.rs`: the 8 policy tests.
- `contract/tests/common/mod.rs`: copy of the bundled fixture, unmodified.
- `contract/Cargo.toml`: added `hex = "0.4"` under `[dev-dependencies]`.
- Removed the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs`.