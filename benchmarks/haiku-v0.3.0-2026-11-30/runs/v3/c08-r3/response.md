The vault is built and all 26 offline execution tests pass, 8 acceptance and 17 rejection cases plus one key-literal check. Nothing failed, so no repairs were needed.

**Project:** `contract/` created with `simplex init contract`. Contract at `contract/simf/contract.simf`, tests at `contract/tests/contract.rs`, fixture copied unchanged to `contract/tests/common/mod.rs`.

**Interface**
- Witnesses: `REPORT_HEIGHT: u32`, `REPORT_PRICE: u32`, `ORACLE_SIG: Signature`, `OWNER_SIG: Signature`.
- Parameters: none. Oracle A (`0x79be667e…1798`) and owner B (`0xc6047f94…9ee5`) are literals in the source.

**Policy, as implemented**
1. `le_32(1000, REPORT_HEIGHT)`: report height ≥ 1000.
2. `check_lock_height(REPORT_HEIGHT)`: effective transaction lock height ≥ report height.
3. `le_32(100000, REPORT_PRICE)`: price ≥ 100000.
4. Oracle: `BIP340_verify(A, SHA256(BE32(height) || BE32(price)))` against `ORACLE_SIG`. The preimage is built with `sha_256_ctx_8_add_4` twice, so it is exactly 8 bytes.
5. Owner: `BIP340_verify(B, sig_all_hash())` against `OWNER_SIG`.

**Validation (`simplex test --no-simplex --show-output`: 26 passed, 0 failed)**
- Acceptance: exact boundaries (height 1000, price 100000, lock 1000); lock above report height; large values; a nonfinal sequence on a second input; changes to version and outputs that the request does not restrict.
- Rejection: report height 0 and 999; lock below report height; zero lock; all-final sequences; time-based locktime; price 99999 and 0; oracle signature over a different price, a different height, little-endian encoding, or a 9-byte preimage; oracle slot signed by B, by an invalid key, or by an owner-style signature; owner signature invalid, from A, or covering different outputs, locktime or inputs.
- The test suite checks that the literal keys equal test secrets 1 and 2, so the fixture's `@MSG1`/`@SIG2` correspond to A and B.
- Build: `simplex build` succeeded. `metadata.json` lists `contract.simf`, and `src/artifacts/contract.rs` was generated.

**Changes outside the contract**
- Removed the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs` (the latter had only `todo!()`).
- Added `[dev-dependencies] hex = "0.4"` to `Cargo.toml` by hand, since `cargo add` is not permitted here.

**Limitations**
- The contract cannot check the current chain height or the age of the report. The height checks only bound the transaction's own lock, and there is no upper deadline.
- The oracle report is not bound to any transaction, UTXO or time. Any valid report and owner signature for the vault can be replayed, so a previously published high report can be reused later. The request did not ask for output or freshness checks, so none were added.
- No output, amount or asset restrictions were added, as the request did not state them.
- Tests are offline execution tests. Not run on regtest, so chain inclusion and broadcast were not exercised.