I built the full lending predicate in `contract/simf/contract.simf`. It compiles, and all 12 tests pass under `simplex test --no-simplex --show-output --no-fail-fast`. The first full run stopped on one failing liquidation test, which was my test's mistake, not the contract's. I fixed the test and reran.

**Interface**
- **Parameters:** `COLLATERAL_ASSET`, `COLLATERAL`, `PRINCIPAL_ASSET`, `PRINCIPAL`, `RATE_BPS`, `EXPIRATION`, `BORROWER_NFT`, `LENDER_NFT`, `PRINCIPAL_HASH`, `LENDER_ACTIVE`, `LENDER_FINAL`, `FEE_ACTIVE` and `FEE_FINAL`. The internal key and the 1000bps protocol rate are literals.
- **Witness:** `SELECTOR` has the type you specified, `Either<Either<(),()>,Either<Either<(u64,u64),u64>,u64>>`. It chooses accept or cancel, partial `(d,x)` or full `d` repayment, or liquidation `d`.
- **Branches:** All five are implemented as specified, with the exact arithmetic, the `S(a,d)` state scripts and the vault algorithm.
  - The vault rules include the no-protocol-vault-check case, the zero-valued outputs when `paid==0`, and the `LF`/`FF` successor selection.
  - Burns require a null-datum output that keeps the NFT asset and amount one.
  - Liquidation calls `check_lock_height(E)`.

**Validation**
- The tests cover every branch with an accepting spend and boundary and single-field rejections. They also check that unrequested restrictions are absent: extra inputs and outputs, unconstrained scripts, and no time condition on repayment.
- The tests build `S(a,d)` independently in Rust (tagged hashes, a sorted tapbranch and a secp tweak). The contract accepted those scripts on the first run, so the two agree.
- Lock-height tests cover below, at and above `E`, all-final sequences, another input being nonfinal, and a time-based lock.
- One test shows two partial repayments of 6 can each be accepted while the resulting state then fails validation.

**Limitations**
- **Weak overflow test:** The overflow test (`RATE_BPS = u64::MAX`) changes the program's commitment, so the state scripts no longer match. It therefore doesn't isolate the overflow rejection.
- **Untested arithmetic edges:** I did not test zero denominator, product overflow or `T` overflow in isolation. `M(x,y,0)` returning 0 is implemented through `divide_64` but has no dedicated test.
- **Burn check:** I read "`output_null_datum(index,0)=Some`" as requiring both the output and its datum at position 0 to be present. A bare output with no datum is rejected.
- **No regtest:** Regtest was unavailable, so this is execution-level testing only, not consensus validation.
- **Host mismatch (left unchanged):** The host's `floor(x*current_collateral/current_debt)` can differ from the predicate's `U(x)`. For example, with `c=1000`, `d=10988` and `x=2000`, the host gets 182 and `U(x)` gives 181. The test only asserts those two numbers, and the contract was not changed.