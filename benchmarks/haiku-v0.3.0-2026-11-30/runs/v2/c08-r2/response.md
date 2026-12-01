The vault is built, compiled, and tested: all 21 offline execution tests pass (`simplex test --no-simplex --show-output`, exit 0).

**Project:** `contract/` (created with `simplex init contract`). The program is `contract/simf/contract.simf`, and `simplex build` emits it in `src/artifacts/metadata.json` (CMR `0f9e5069…2cd75e`). I removed the sample `p2pk.simf` and its dummy test.

**Interface**
- No deployment parameters. Keys are fixed literals in the source: oracle `A = 79be667e…1798`, owner `B = c6047f94…9ee5`.
- Witnesses (spender-supplied):
  - `REPORT_HEIGHT: u32`
  - `REPORT_PRICE: u32`
  - `ORACLE_SIG: Signature`, a BIP340 signature over `SHA256(BE32(height) || BE32(price))`, exactly 8 bytes
  - `OWNER_SIG: Signature`, a BIP340 signature over `jet::sig_all_hash()`

**Predicate (all must hold)**
1. `report_height >= 1000`
2. `jet::check_lock_height(report_height)`: effective transaction lock height ≥ report height. Equality is allowed.
3. `report_price >= 100000`
4. Oracle signature verifies over the 8-byte report digest.
5. Owner signature verifies over `sig_all_hash`.

**Validation (21 tests, all passing)**
- Acceptance: exact lower bounds, lock above report height, a 499,999,999 lock, large height and price, changed outputs/version/extra inputs with the oracle report reused, and spending from the second input.
- Rejection, each confirmed at the execution stage: report height 999, lock below report height, final sequence disabling the lock, time-based locktime, price 99,999 and 0, invalid or wrong-key oracle signatures, oracle signature over `sig_all_hash`, a report signed for different values, little-endian or wrong-length digests, invalid or wrong-key owner signatures, and owner signature not covering outputs, inputs or locktime.
- A test confirms the fixture's test keys 1 and 2 equal `A` and `B`, so the signatures are real for the requested keys.

**Repair:** Three of my own test bugs surfaced and were fixed: a two-input test lacked nLockTime 1000, a locktime of `u32::MAX - 1` was a time lock, and a "wrong values" case signed the same values it witnessed. The contract itself needed no changes.

**Limitations**
- The oracle report is not bound to the transaction, and nothing bounds how old it is. Any previously issued report with height ≥ 1000 and price ≥ 100000 still works.
- The lock is a lower bound only. The program cannot read chain height or UTXO age and has no expiry; once the lock is met, the owner can spend at any time.
- The program adds no output, asset, or fee restrictions. The owner signature is the only authorization, so the owner can send funds anywhere.
- Tests are offline execution checks on the transaction environment via the fixture. I did not run regtest or consensus validation, so inclusion is unverified.
- I added `hex = "0.4"` to `[dev-dependencies]` by hand because I could not run `cargo add`. It built without issue.