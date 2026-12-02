I built the three-branch covenant and its tests pass: `simplex build` compiles, and `simplex test --no-simplex --show-output` ran 11 tests with 11 passing.

**Layout** (project made with `simplex init contract`)
- `contract/simf/contract.simf` reads the witnesses and dispatches to a branch.
- `contract/simf/branches/swap.simf` holds the swap branch.
- `contract/simf/branches/exit.simf` holds withdrawal and reclaim.
- `contract/simf/lib/tx.simf` holds shared helpers for explicit amounts, scripts, output checks, index checks and the user signature.
- `contract/tests/offer_test.rs` has the tests, and `tests/common/mod.rs` is the fixture copied unchanged.

**Interface**
- **Params:** `COLLATERAL_ASSET`, `PREMIUM_ASSET`, `SETTLEMENT_ASSET` (each `u256`), `COLLATERAL_PER_CONTRACT: u64`, `PREMIUM_PER_COLLATERAL: u64`, `EXPIRY_TIME: u32` and `USER_PUBKEY` (x-only key).
- **Witnesses:** `SELECTOR: Either<(u64, bool), Either<(), ()>>`, where Left is swap, Right(Left) is withdrawal and Right(Right) is reclaim. `USER_SIGHASH_ALL: Signature` is read for every branch but verified only for withdrawal and reclaim.
- **Swap:**
  - Index is 0 or 1, and input 1's script equals input 0's.
  - Input assets are not compared.
  - The 128-bit product `c * PREMIUM_PER_COLLATERAL` must have a zero high limb.
  - With change, reserve outputs 0 and 1 keep their input scripts with the configured assets and the subtracted amounts, and a borrow rejects. Settlement, collateral and premium outputs are then 2, 3 and 4.
  - Without change, `c` and `p` must equal the available amounts, and those outputs are 0, 1 and 2.
  - The settlement output uses input 0's script, and `div_mod_64(s, COLLATERAL_PER_CONTRACT)` must give `(c, 0)`.
  - Recipient scripts are unconstrained, and there is no signature or time check.
- **Withdrawal:** index 0, input 0 is the explicit settlement asset with amount `s`, the signature is verified, and output 0 carries settlement asset amount `s` at any script.
- **Reclaim:** `check_lock_time(EXPIRY_TIME)`, index 0 or 1, input 1's script equals input 0's, input 0 is the collateral asset and input 1 the premium asset, the signature is verified, and outputs 0 and 1 carry the full amounts `c` and `p`.

**Validation**
- **Swap accepts:** with and without change, at both indices, with zero change, with non-reserve input assets, and after expiry with an invalid signature witness.
- **Swap rejects:** index 2, a script mismatch, wrong change amounts, assets or scripts, wrong settlement script, asset or amount, wrong recipient outputs, a missing output, borrow, no-change partial amounts, and a change-layout transaction used with the no-change flag. It also rejects premium overflow beyond 64 bits.
- **Zero multiplier:** accepts `c=0, s=0` and rejects `s>0` or `c>0`.
- **Withdrawal:** accepts a valid spend, even with extra inputs and a low locktime. It rejects wrong or invalid signatures, a signature that doesn't commit to the transaction, index ≠ 0, a wrong input asset, and a wrong output amount or asset.
- **Reclaim:** accepts at exactly `EXPIRY_TIME` (600000000) and after it, at both indices. It rejects locktime one below expiry, all-final sequences, a height-type locktime, bad signatures, index 2, a script mismatch, wrong input or output assets or amounts, and a signature over different outputs.

**Limitations**
- The tests run only the Simplicity program against a fixture transaction. Regtest wasn't available, so nothing was funded or broadcast, and I didn't use `--fuzz`.
- I tested with sample assets, a multiplier of 5, a premium rate of 3 and key `@PK1`. I didn't deploy with keys A, B or C. Those aren't params of this contract; the user key is `USER_PUBKEY`.
- I didn't test confidential (non-explicit) amounts. They should reject through `unwrap_right`.
- As specified, swaps need no signature and have no time limit. Withdrawal and reclaim don't check that the paired reserve input uses the same branch.