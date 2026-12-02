I built the full lending predicate and it compiles with `simplex build`. All 21 tests ran under `simplex test --no-simplex --show-output` and passed. The only failure along the way was in my test code: the arithmetic-helper test left out three parameters its module needs, and I fixed it. I made no fuzz runs, and regtest wasn't available.

## Interface
**Parameters:** `CA, PA, BN, LN, PH, LA, LF, FA, FF` (u256) · `C, P, R` (u64) · `E` (u32). The internal key `50929b74…3ac0` is a fixed literal, not a parameter.

**Witness `ACTION`:** `Either<Either<(),()>, Either<Either<(u64,u64),u64>,u64>>`
- `Left(Left(()))` acceptance · `Left(Right(()))` cancellation
- `Right(Left(Left((d,x))))` partial repayment · `Right(Left(Right(d)))` full repayment · `Right(Right(d))` liquidation

**Files:**
- `contract/simf/contract.simf` holds only the dispatch.
- Each spending path has its own file in `simf/branches/` (5 files).
- Shared helpers are in `simf/lib/`:
  - `math.simf`: `M`, `I`, `T`, `Q`, `U`
  - `state.simf`: `S(a,d)`
  - `checks.simf`: input/output checks, burns, collateral validation
  - `vault.simf`: the vault rules

## How the rules are implemented
- **`M(x,y,z)`:** the product must fit in u64 (otherwise the spend is rejected), then it uses the native `divide_64`, so a zero denominator returns 0 instead of rejecting.
- **Other arithmetic:** additions and subtractions are checked, and `min` uses the native jet.
- **State script `S(a,d)`:** each state field is hashed as a tapdata leaf of its 32-byte value. These combine with `tapleaf_hash()` through `build_tapbranch`, the root tweaks the fixed key via `build_taptweak`, and the result is `SHA256(0x5120 || tweaked_x)`.
- **Burns:** the output must be null-data (`output_null_datum(i,0)` is `Some`, via the standard library's `assert_output_is_op_return`) and must carry exactly one unit of the named NFT.
- **Repayments:** the vault algorithm follows your spec exactly. When `paid == 0` it never looks at vault inputs. When `protocol_paid >= Q(I)` it skips every protocol-vault check.

## What the tests check
- **State scripts are checked independently.** The tests compute `S(a,d)` in Rust from Elements tagged hashes and a secp256k1 key tweak. The only value taken from the transaction environment is the leaf hash, and a test confirms it matches the program's commitment.
- **Every branch has acceptance tests:**
  - **Acceptance:** NFT scripts can be anything, extra inputs/outputs are allowed, and there is no expiration check.
  - **Cancellation:** accepted with or without a collateral output.
  - **Partial repayment:** first installment; `x = d−1`; a zero-valued protocol output is still required; a later installment with a finalized protocol vault does no protocol checks; a later installment with an active protocol vault.
  - **Full repayment:** from the start, after the fee is fully paid, with an active protocol vault, after expiration, and with `d = 0`.
  - **Liquidation:** at height exactly `E` and above it, plus a partially repaid state.
- **Every requirement has a rejection test:**
  - wrong current index
  - wrong state script, amount or asset
  - collateral equation fails
  - `x = 0` and `x = d`
  - wrong vault amount or script (`LA`/`LF`, `FA`/`FF`)
  - required vault input missing, or at the wrong script
  - NFT not burned, or wrong NFT asset/amount
  - lock height `E−1`, a time-type locktime, and all inputs final
  - interest product overflows u64
- **Edge semantics are confirmed:**
  - With `P = 0`, `T = 0` and `U(x)` returns 0 without rejecting.
  - The lender vault's input amount is never compared with a reconstructed cumulative entitlement.

## Limitations and notes
- **Rounding doesn't compose (behaviour you specified, kept as is).** A test shows it: installments of 100 and then 300 leave collateral of 963 at debt 10100. The next validation needs `c + U(400) = c + 38 = 1000`, so it rejects 963 and accepts 962. That state can only be spent if the earlier outputs were built differently.
- **Host mismatch:** the host builder releases `floor(x·current_collateral/current_debt)`, while this predicate requires `U(x) = floor(x·C/T)`. After earlier rounding the two can differ, and then the predicate rejects the host's transactions. I left the predicate's check unchanged.
- **Not checked here, as you specified:** collateral payout destinations, transaction or input/output counts, fees, issuance, and signatures. Liquidation's time condition is only a lower bound on the transaction's lock height, not the actual chain height. Full repayment and partial repayment stay possible after expiration.
- **No index addition:** all indices are fixed literals, so the checked u32 index addition was never needed.
- **Test sample values:** the asset IDs and script hashes in the tests are placeholders I chose. `PH`, `LA`, `LF`, `FA` and `FF` would come from the host's derivations, which I didn't build.