I built the three-branch offer covenant in `contract/`. It compiles without errors, and all 26 offline tests passed on the first run (`simplex test --no-simplex --show-output`). Nothing had to be repaired, and I didn't run any fuzz tests.

## Interface

**Parameters:** `COLLATERAL_ASSET_ID`, `PREMIUM_ASSET_ID`, `SETTLEMENT_ASSET_ID` (32 bytes each), `COLLATERAL_PER_CONTRACT: u64`, `PREMIUM_PER_COLLATERAL: u64`, `EXPIRY_TIME: u32`, `USER_PUBKEY` (32-byte x-only key).

**Witnesses:**
- `SELECTOR: Either<(u64, bool), Either<(), ()>>` picks the branch: swap `(c, change)`, withdrawal, or reclaim.
- `USER_SIGHASH_ALL: Signature` is always read, but only checked for withdrawal and reclaim.

**Layout:** `simf/contract.simf` only reads the witnesses and picks the branch. Each branch has its own file (`simf/branches/swap.simf`, `withdraw.simf`, `reclaim.simf`), and shared checks are in `simf/lib/checks.simf`. All amount, asset and script reads, the checked subtraction and the checked product come from the standard library. The settlement ratio check uses the raw `jet::div_mod_64`, so a zero multiplier gives `(0, s)` instead of being rejected.

## Branches as implemented
- **Swap:**
  - The current input is 0 or 1, and inputs 0 and 1 have the same script. Their explicit amounts are read, but their asset IDs are not compared.
  - The premium is `p = c × PREMIUM_PER_COLLATERAL`, computed at 128 bits; the spend is rejected if the high half is nonzero.
  - **With change:** outputs 0 and 1 must be the reserve change (`c_available − c` and `p_available − p`, each rejected if it would go below zero), with matching scripts and configured assets. Outputs 2, 3 and 4 are settlement, collateral and premium.
  - **Without change:** `c` must equal `c_available` and `p` must equal `p_available`, and outputs 0, 1 and 2 are settlement, collateral and premium.
  - The settlement output must have input 0's script, the settlement asset, and an amount `s` where `div_mod_64(s, COLLATERAL_PER_CONTRACT)` is exactly `(c, 0)`.
  - There is no signature or time check.
- **Withdrawal:** the current input is 0, and input 0 is an explicit settlement amount `s`. The user's signature must be valid, and output 0 must carry the settlement asset and `s`, at any script.
- **Reclaim:** requires `check_lock_time(EXPIRY_TIME)`. The current input is 0 or 1, the two reserve inputs share a script, input 0 is collateral `c` and input 1 is premium `p`. The user's signature must be valid, and outputs 0 and 1 must return the full `c` and `p`.

## What the tests cover
- **Accepted:**
  - A swap with change and one without, each executed at input 0 and at input 1.
  - A swap with zero change.
  - A swap with an invalid or wrong signature, and a swap after expiry.
  - A swap whose input asset IDs are arbitrary.
  - Arbitrary recipient scripts and extra outputs or inputs.
  - Withdrawal, including with extra inputs and with any lock time.
  - Reclaim at exactly the expiry time and after it, at both inputs, with an unrelated ratio of collateral to premium.
  - A zero multiplier with `c = 0` and `s = 0`.
- **Rejected:**
  - Current input index 2.
  - Mismatched or missing reserve input.
  - Confidential input amount, and confidential settlement amount.
  - Change that would go below zero on either reserve.
  - Wrong amount, asset or script on each change output.
  - Settlement output with a nonzero remainder, a wrong quotient, or the wrong asset or script.
  - Recipient output with the wrong amount or asset, or missing.
  - Partial amounts without change, and the change flag not matching the output layout.
  - A product that overflows 64 bits. The same transaction is accepted when the rate is 0, so the rejection comes from the overflow check.
  - Zero multiplier with `s > 0`.
  - Withdrawal or reclaim with a wrong, invalid, or other-transaction signature, wrong index, wrong asset or amount, or missing outputs.
  - Reclaim with lock time one second before expiry, a height-type lock time, or all input sequences final.

## Limitations
- This contract only checks one input's spending conditions. Nothing ties the two reserve inputs' selector choices together. A swap doesn't check that the reserve inputs actually hold collateral and premium, and doesn't count earlier settlement outputs. All of this is as you specified, but the contract alone doesn't guarantee the protocol's economics.
- I added no positivity, rate, asset-distinctness, fee or input/output-count checks.
- The standard library is pinned to its git source without a release tag. Pin a tag before deploying, because the library's code becomes part of the contract's address.