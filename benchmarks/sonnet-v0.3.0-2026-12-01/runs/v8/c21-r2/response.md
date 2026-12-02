I built the full lending predicate in `contract/simf/contract.simf`. It compiles, and all 24 tests pass under `simplex test --no-simplex`. I did not run `--fuzz` or regtest.

**Interface**
- All 13 immutable parameters are `param::` values: `CA, C, PA, P, R, E, BN, LN, PH, LA, LF, FA, FF`. There is one witness, `SELECTOR`, typed `Either<Either<(),()>, Either<Either<(u64,u64),u64>, u64>>`:
  - `Left(Left(()))` is acceptance and `Left(Right(()))` is cancellation.
  - `Right(Left(Left((d,x))))` is partial repayment and `Right(Left(Right(d)))` is full repayment.
  - `Right(Right(d))` is liquidation.
- `contract.simf` only dispatches. The five spending paths are in `simf/branches/loan.simf`. The helpers are in `simf/lib/`: `math`, `state`, `checks` and `vault`.
- All five branches follow your spec as written. That includes `M()` with its zero-denominator and product-overflow behaviour, `S(a,d)` from the tapdata and tapbranch jets, and the collateral check with `U(T-d)`. It also covers the burn checks, the lender and protocol vault algorithm, and `check_lock_height(E)` for liquidation.
- The sample keys A, B and C are not used, because the request assigns them nowhere.

**What the tests ran**
- **`tests/loan.rs`:** 14 tests, with an independent Rust model of `S(a,d)`. They cover:
  - **Acceptance:** every authorized path, including both vault regimes (`paid==0` and `paid>0`), protocol vault finalized versus not, `LF`/`FF` switching, and liquidation exactly at `E`.
  - **Rejection:** one case per requirement, such as wrong index, script, asset or amount. The `x` bounds, final sequences, a time-based locktime and a state script built from a different program commitment also reject.
  - **Rounding quirk:** the rounding inconsistency is reproduced and kept. After two partial payments, collateral 865 at d=950 fails the next validation.
- **`tests/helpers.rs`:** 10 direct tests of every `pub fn` in `simf/lib/`, including `mdiv` with a zero denominator and an overflowing product, and `u64` overflow under other deployments.

**Host mismatch**
The host computes the partial release as `floor(x*current_collateral/current_debt)`, but this predicate uses `U(x) = floor(x*C/T)`. After earlier rounding the two can differ, so a host-built repayment can be rejected here. I left the predicate as specified. In the test scenario, a partial payment of x=100 at d=1050 with collateral 955 releases `U(100)=90`. The host would release `floor(100*955/1050)=90`, so no gap there. The gap shows up in the next step, where validation uses `U(T-d)`.

**Limitations**
- Tests use placeholder deployment values with one scenario of C=1000, P=1000 and R=1000. The assets, vault hashes and `E` are test constants, not real deployments.
- The tests don't cover confidential values or issuance.
- Only the spending predicate was built. Host construction, the authorization and vault programs, and transaction-wide economic guarantees are outside it.