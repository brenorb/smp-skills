I built the three-branch collateral-plus-premium covenant. It compiles, and all 24 tests pass under `simplex test --no-simplex --no-fail-fast`, which includes 5 direct tests of the shared helpers. I did not run `--fuzz`, and regtest is unavailable.

**Interface**
- **Parameters:** `COLLATERAL_ASSET_ID`, `PREMIUM_ASSET_ID`, `SETTLEMENT_ASSET_ID` (all `u256`), `COLLATERAL_PER_CONTRACT: u64`, `PREMIUM_PER_COLLATERAL: u64`, `EXPIRY_TIME: u32` and `USER_PUBKEY: u256` (x-only).
- **Witnesses:** `SELECTOR: Either<(u64, bool), Either<(), ()>>` and `USER_SIGHASH_ALL: Signature`. The signature is read for every branch but verified only for withdrawal and reclaim.
- **Layout:** `simf/contract.simf` holds only `main`. The branches are in `simf/branches/swap.simf`, `withdraw.simf` and `reclaim.simf`, and the shared helpers are in `simf/lib/checks.simf`.

**Behaviour**
- **Swap:**
  - It checks that the current index is 0 or 1 and that input 1 has input 0's script.
  - The input amounts must be explicit, and their asset IDs are not compared.
  - `p = c * PREMIUM_PER_COLLATERAL` uses std `mul_64`, which panics if the high limb is nonzero.
  - With change, outputs 0 and 1 are the reserve change (`c_available-c`, `p_available-p`, borrow rejects, zero allowed) and outputs 2/3/4 are settlement/collateral/premium. Without change, `c` and `p` must equal the available amounts and the outputs are 0/1/2.
  - The settlement output uses input 0's script and the settlement asset, and `div_mod_64(s, COLLATERAL_PER_CONTRACT)` must equal `(c, 0)`. There is no division-zero rejection.
  - Recipient scripts are unconstrained, and there is no signature or time check.
- **Withdraw:** The index must be 0, input 0 must be explicit settlement `s`, the signature must verify, and output 0 must be settlement `s` at any script.
- **Reclaim:** It calls `check_lock_time(EXPIRY_TIME)` and requires index 0 or 1, equal input scripts, input 0 explicit collateral `c` and input 1 explicit premium `p`, and a valid signature. Outputs 0 and 1 carry those assets and full amounts at any script.

**Validation**
- **Swap:** I tested both indices, with and without change, zero change, and borrow rejection. I also tested every output's amount, asset and script, remainder rejection in the settlement division, missing outputs, the 64-bit product overflow, and the zero `COLLATERAL_PER_CONTRACT` and zero `PREMIUM_PER_COLLATERAL` cases. A swap passes with a garbage signature, a locktime past expiry, and arbitrary input assets.
- **Withdraw:** I tested acceptance, a wrong or invalid signature, the signature covering outputs, wrong asset, amount or index, and a missing output.
- **Reclaim:** I tested lock boundaries (exactly at, one below, and a height-type lock), final sequences, a zero expiry, signatures, and wrong assets, amounts or scripts.

**Limitations**
- **Time check:** `check_lock_time` compares against the effective time lock, so `EXPIRY_TIME` must be at least 500000000 to be meaningful. A smaller value is a height-style number that a time lock satisfies.
- **No sample keys:** The request assigns no keys, so `USER_PUBKEY` is a parameter and the tests use test key 1 (`@PK1`). I did not build an instance with keys A/B/C.
- **Unbound branches:** As specified, nothing binds the other reserve input's branch or witness. Other inputs and ledger consensus are outside this predicate.
- **Std library not pinned:** `Simplex.toml` has no tag for the standard library, so pin one before deployment, because the library's code is part of the address.