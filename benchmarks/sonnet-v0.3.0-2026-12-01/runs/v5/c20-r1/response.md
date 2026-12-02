I built the full three-branch offer covenant and compiled it with `simplex build`. All 21 tests pass under `simplex test --no-simplex`. I didn't run the regtest or fuzz modes, and the `simf/lib` helpers in `common.simf` have no direct unit tests.

My first test run had one failure, in my own test setup. `check_lock_time` takes a time-unit lock, so an expiry of 1000 can never pass. I moved the test expiry to `500001000` and the contract needed no change.

## Interface
Entry point: `contract/simf/contract.simf`. The branches live in `simf/branches/{swap,withdraw,reclaim}.simf`, with shared helpers in `simf/lib/common.simf`. Standard-library helpers come from `std` via `simplex install`.

- **Params:**
  - `COLLATERAL_ASSET_ID`, `PREMIUM_ASSET_ID` and `SETTLEMENT_ASSET_ID` are `u256`.
  - `COLLATERAL_PER_CONTRACT` and `PREMIUM_PER_COLLATERAL` are `u64`.
  - `EXPIRY_TIME` is `u32`.
  - `USER_PUBKEY` is a 32-byte x-only key. The request didn't assign A, B or C to any parameter, so I left it as a parameter rather than a literal.
- **Witnesses:**
  - `PATH: Either<(u64, bool), Either<(), ()>>` picks swap, withdrawal or reclaim.
  - `USER_SIGHASH_ALL: Signature` is read in `main` on every path. It is verified only for withdrawal and reclaim, against `jet::sig_all_hash()`.
- **Swap:**
  - It follows your spec for the index, shared-script, 128-bit product, change and no-change rules.
  - The input asset IDs are not compared.
  - The settlement output is checked with `div_mod_64(s, COLLATERAL_PER_CONTRACT) == (c, 0)`, with no division-zero rejection.
  - The swap needs no signature and has no time check.
- **Withdraw and reclaim:** both follow your spec, including `check_lock_time(EXPIRY_TIME)` on reclaim.

## Tests
`tests/offer_test.rs` runs real transactions through the skill's fixture. It has acceptance cases for every path and rejection cases for each requirement. The cases that need extra attention:
- **Swap:**
  - Both current indices (0 and 1) are accepted, with and without change.
  - Zero change is accepted.
  - Borrow on either reserve and `u64` product overflow are rejected, and a product that exactly fits is accepted.
  - A zero `COLLATERAL_PER_CONTRACT` requires c=0 and s=0.
  - Input assets aren't compared, recipient scripts are free, and swaps need no signature or locktime.
  - The settlement amount, asset and script, and each change and recipient output, are checked.
- **Withdraw:** index, asset, output amount and asset, and signature are checked. Any output script, extra inputs and extra outputs are accepted. The signature covers the outputs.
- **Reclaim:**
  - The lock boundary is exact (`T` accepted, `T-1` rejected).
  - A final sequence and a height-unit lock are rejected.
  - Input assets, differing scripts, output assets and amounts, and the signature are checked.
  - The signature covers the outputs.
  - Index 2 is rejected.

## Limitations
- Confidential amounts and assets are not tested. Rejection of a missing input is tested.
- The permissive behaviours your spec lists, such as no check on settlement accumulation, are as specified, not fixed.