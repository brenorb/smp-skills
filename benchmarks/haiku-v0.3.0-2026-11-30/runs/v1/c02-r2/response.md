The contract is built and all 10 offline execution tests pass.

**Project:** `contract/` (created with `simplex init contract`)

**Contract:** `contract/simf/contract.simf`
- Deployment parameter: `param::EXPECTED_KEY_HASH` (`u256`), fixed at instantiation and not spender-supplied.
- Witnesses: `witness::PUBLIC_KEY` (`Pubkey`, the 32-byte x-only key) and `witness::SIGNATURE` (`Signature`, 64 bytes).
- Logic: SHA-256 over the 32 raw key bytes, `assert!` equality with the parameter, then `jet::bip_0340_verify((public_key, jet::sig_all_hash()), signature)`.
- No other restrictions: no output, locktime, version, or fee checks.

**Validation**
- `simplex build` covered `contract.simf` in `src/artifacts/metadata.json` and generated its binding. The metadata CMR uses default arguments, so it is not the deployed CMR.
- Before writing the policy tests, I checked the requested literal `132f39…` against known keys. Sample key A (`79be…`) hashes to it, and it matches fixture key 1. Keys B and C, and fixture keys 2–8, do not match.
- `simplex test --no-simplex --show-output`: 10 tests run, 10 passed. They cover:
  - Accepted: the expected key with a valid signature, across version 1, locktime 500000, and a two-input transaction.
  - Rejected at execution: an invalid signature; a signature by another key with key 1 revealed; key 2 with its own valid signature (its hash must differ, asserted explicitly); a signature over a transaction altered after signing.
  - Parameter binding: with key 2's hash deployed, key 2 is accepted and key 1 rejected.
  - Stage failures: missing signature witness fails at satisfaction; a malformed 2-byte signature fails at witness parsing.

**Limitations**
- The tests use the bundled offline fixture, with synthetic UTXO and empty scripts, not a funded chain transaction. Nothing ran on regtest or a node.
- `cargo check --offline` was not run, because direct Cargo is prohibited here. The generated bindings compiled as part of the `simplex test` run.
- The positive path uses the known fixture key 1 (secret 1), the only key I found matching the literal; I did not derive a different preimage.
- The scaffold's sample `p2pk.simf` and `p2pk_test.rs` were removed.