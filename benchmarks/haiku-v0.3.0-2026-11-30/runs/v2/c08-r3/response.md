The vault is built and its 22 offline execution tests pass: 6 acceptance cases and 16 rejection cases, all run under `simplex test --no-simplex --show-output`.

**Project:** `contract/` (created with `simplex init contract`). The program is `contract/simf/contract.simf`. `simplex build` succeeded and `src/artifacts/metadata.json` lists `contract.simf`.

**Interface**
- No deployment parameters. Oracle A (`79be667e…1798`) and owner B (`c6047f94…09ee5`) are literal constants in the source.
- Witnesses:
  - `REPORT_HEIGHT: u32`
  - `REPORT_PRICE: u32`
  - `ORACLE_SIG: Signature` (64 bytes)
  - `OWNER_SIG: Signature` (64 bytes)

**Conditions (all must hold)**
1. `1000 <= REPORT_HEIGHT`
2. `REPORT_HEIGHT <= jet::tx_lock_height()` (effective transaction height lock)
3. `100000 <= REPORT_PRICE`
4. Oracle A verifies over `H(BE32(REPORT_HEIGHT) || BE32(REPORT_PRICE))`. The preimage is built with a SHA-256 context: 8 bytes, height then price.
5. Owner B verifies over `jet::sig_all_hash()`, the native full-transaction digest.

**Validation**
- Acceptance: minimum boundaries (height 1000, price 100000, locktime 1000); locktime above the report height; price `u32::MAX`; changed outputs and an extra input when the owner signed that same transaction.
- Rejection, each checked to fail at execution: height 999; locktime below the report height; zero locktime; final sequence disabling the lock; time-based locktime (500000000); price 99999; oracle signature for a different price or height; little-endian preimage; oracle signature by B's key; invalid oracle signature; owner signature by A's key; owner signature over the oracle message; invalid owner signature; owner signature for other outputs; owner signature not covering an extra input.

**Limitations**
- Not run on regtest. The session was offline and I did not run a fund-and-spend flow, so only execution in the offline transaction environment is verified, not chain inclusion.
- The lock is a lower bound only. The contract cannot check chain height, report freshness or an expiry. An old oracle report can be used in any transaction whose lock meets its height.
- The owner can send funds to any outputs. The request has no output or asset restrictions, so none were added.
- The oracle signature has no domain separation, so it is not bound to this contract. This follows the requested message format.
- The tests use the test keys for A and B (secrets 1 and 2). These are not live keys.
- I added `hex = "0.4"` to `[dev-dependencies]` by editing `Cargo.toml` directly, since no `cargo` command was available. It compiled and ran.
- I removed the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs`.