I built the contract at `contract/simf/contract.simf`. `simplex build` succeeds, and all 21 tests pass under `simplex test --no-simplex --show-output`. I didn't run `--fuzz`, and regtest wasn't available.

**Interface**
- **Parameters:** `COLLATERAL_ASSET`, `PREMIUM_ASSET` and `SETTLEMENT_ASSET` (u256), `COLLATERAL_PER_CONTRACT` and `PREMIUM_PER_COLLATERAL` (u64), `EXPIRY_TIME` (u32), and `USER_PUBKEY` (u256, x-only). The task assigned no sample keys to this contract, so the user key stays a parameter.
- **Witnesses:**
  - `SELECTOR: Either<(u64,bool), Either<(),()>>` picks swap, withdrawal or reclaim.
  - `USER_SIGHASH_ALL: Signature` is always read, but only checked for withdrawal and reclaim.
- **Layout:** the branches and `main` are in `simf/contract.simf`. The shared checks are in `simf/lib/checks.simf`, built on the standard library getters and asserts.

**Policy as implemented**
- **Swap:**
  - Index must be 0 or 1, and input 1's script must equal input 0's.
  - Amounts come from inputs 0 and 1 without checking their asset IDs.
  - `p = c*PREMIUM_PER_COLLATERAL` is a 128-bit product, rejected unless the high limb is zero.
  - With change, outputs 0 and 1 are the reserve change (borrow rejects, zero is allowed) and outputs 2/3/4 are settlement, collateral and premium. Without change, `c` and `p` must equal the available amounts and the outputs are 0/1/2.
  - The settlement output has input 0's script and the settlement asset. Its explicit amount `s` must satisfy `div_mod_64(s, COLLATERAL_PER_CONTRACT) == (c, 0)`, with no zero-divisor rejection.
  - The collateral and premium recipient outputs are checked for asset and amount only. No signature or time check applies.
- **Withdrawal:** index must be 0, input 0 must be an explicit settlement-asset amount `s`, and the signature is verified. Output 0 must be the settlement asset with amount `s`, at any script.
- **Reclaim:**
  - `check_lock_time(EXPIRY_TIME)` must pass, index must be 0 or 1, and the two input scripts must match.
  - Input 0 must be the collateral asset and input 1 the premium asset. The signature is verified.
  - Outputs 0 and 1 must carry the full amounts of those two assets, at any script.

**Tests** (`tests/offer_test.rs`)
- **Swap acceptances:** both input indices, with and without change, zero change, and a zero exchange.
- **Swap rejections:**
  - Each wrong output field: asset, amount and script.
  - A missing output, a borrow on either reserve, and a no-change mismatch.
  - A settlement amount that is not a multiple of the ratio.
  - A 64-bit product overflow, tested at the exact boundary.
  - A zero multiplier, which only accepts `c=0, s=0`.
  - A bad current index and mismatched reserve scripts.
- **Withdrawal:** acceptance, plus rejections for a wrong or invalid signature, wrong index, asset and amount, and a missing output. A signed variant with changed outputs is rejected.
- **Reclaim:**
  - Acceptance at both indices at exactly `EXPIRY_TIME` and one above it.
  - Rejection before expiry, at a height-type lock time, and with all-final sequences.
  - Rejection for a wrong or invalid signature, wrong assets, amounts or scripts, a missing output, and index 2. A signed variant with changed outputs is rejected.
- **`require_settlement` helper:** tested directly at its edge values.

**Limitations**
- Paired inputs are not bound to each other's selector or witness. This matches the specification.
- Swaps are permitted after expiry, and a reclaim can follow a swap. This is also as specified.
- Tests use the fixture's explicit amounts, not confidential ones, and don't run on a node.
- The standard library is installed without a pinned tag. Pin one before deploying, because the library code is part of the address.