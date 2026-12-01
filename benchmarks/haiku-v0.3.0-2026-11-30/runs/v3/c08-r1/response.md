The vault is built and all 19 offline execution tests pass. I did not run a regtest spend.

**Project:** `contract/` (created with `simplex init contract`). The spending program is `contract/simf/contract.simf`. `simplex build` succeeded and `src/artifacts/metadata.json` lists `contract.simf`, with CMR `d2b0a359…8242f`.

**Interface** (no deployment parameters; both keys are literals from the request)
- Oracle A: `79be667e…1798`. Owner B: `c6047f94…9ee5`.
- Witnesses: `REPORT_HEIGHT: u32`, `REPORT_PRICE: u32`, `ORACLE_SIG: Signature`, `OWNER_SIG: Signature`.

**Checks, all required**
1. `report_height >= 1000`.
2. `check_lock_height(report_height)`: the effective transaction lock height is at least the report height. Equality is not required.
3. `report_price >= 100000`.
4. `ORACLE_SIG` is a BIP340 signature by A over `SHA256(BE32(height) || BE32(price))`, which is exactly 8 preimage bytes.
5. `OWNER_SIG` is a BIP340 signature by B over `jet::sig_all_hash()`.

**Validation**
- `simplex test --no-simplex --show-output`: 19 tests run, 19 passed.
- Acceptance: exact boundaries (1000 / 100000 / lock 1000), lock above the report height, the largest height lock (499999999) and maximum u32 price, and unrequested changes (version, outputs, an extra input) still accepting.
- Rejection, height and price: height 999, price 99999 and price 0.
- Rejection, lock: lock below report height, final sequence (disables the lock), and a time-based locktime of 500000000.
- Rejection, oracle: mismatched height or price, signature by B, invalid signature, little-endian encoding, and an unhashed 32-byte preimage.
- Rejection, owner: signature by A, invalid signature, and signatures that commit to locktime, outputs and inputs.
- The fixture's `@MSG1` and `@SIG2` sign with the same secrets as A and B, and the acceptance tests pass, so the literal keys match the test keys.

**Limitations**
- Offline execution only. No regtest funding, broadcast or consensus inclusion was tested.
- The program has no output, amount or payout restriction. Once the lock and report checks pass, the owner can send the funds anywhere.
- Oracle reports are not bound to the UTXO or transaction. Any previously signed valid report can be reused, as long as the spend's lock height is at least the report height.
- Timelocks are lower bounds only. There is no expiry, and the chain height and clock are not read.
- Effective height locks exist only below 500000000, so report heights of 500000000 or more can never be satisfied.
- Changes I made: `Simplex.toml` is unchanged (default build settings). I deleted the unused `p2pk.simf` and its dummy test, and added the `hex = "0.4"` dev-dependency required by the fixture. The fixture was copied unchanged to `tests/common/mod.rs`. `skill/` was not modified.