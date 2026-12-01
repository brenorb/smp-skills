The contract is built and all 11 offline execution tests pass. The requested hash matches fixture key 1, so the accept path runs against the real program.

**Interface** (`contract/simf/contract.simf`)
- No deployment parameters. The expected hash `0x132f39a9…0e51def` is a literal in the program.
- Witnesses: `PUBLIC_KEY: Pubkey` (32-byte x-only key) and `SIGNATURE: Signature` (64 bytes).
- Logic: SHA-256 the 32 raw key bytes, assert equality with the literal, then `jet::bip_0340_verify((pk, jet::sig_all_hash()), sig)`.

**Validation**
- `simplex build` succeeded. `src/artifacts/metadata.json` lists `contract.simf` with CMR `3fb2ed65…5d184f`, and the binding was generated.
- `simplex test --no-simplex --show-output`: 11 of 11 passed, using the copied `contract_test_fixture.rs` as `tests/common/mod.rs`.
  - Accepted: fixture key 1 with its valid signature; the same with non-default version/locktime; the same with a second input present.
  - Rejected at execution: invalid signature; signature from another key; transaction altered after signing; keys 2–8 with their own valid signatures (hash gate).
  - Rejected at other stages: missing `PUBLIC_KEY` or `SIGNATURE` (satisfaction); 1-byte signature (witness parsing).

**Things to know**
- The literal is the SHA-256 of fixture key 1, whose x-only key is sample key A (secret scalar 1). That is a public, well-known key, so anyone who knows it can satisfy this program. This follows from the fixed hash you requested; it is not a deployment choice I made.
- My first test assumed no fixture key matched the literal and failed on that premise. I corrected it to use key 1 and did not add a variant program.
- Not run: `cargo check --offline`, because direct Cargo commands were not permitted. The generated bindings were produced by `simplex build`.
- Not run: regtest or chain inclusion. The tests are offline execution in a synthetic Elements environment with empty scripts and one dummy output.

**Changes made**
- Removed the sample `simf/p2pk.simf` and `tests/p2pk_test.rs`.
- Added `[dev-dependencies] hex = "0.4"` to `Cargo.toml`.
- `src/lib.rs` has the single `pub mod artifacts;` line.
- `skill/` and `toolbox/` are unchanged.