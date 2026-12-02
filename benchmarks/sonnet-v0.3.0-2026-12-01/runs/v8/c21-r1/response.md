I built the full lending predicate in `contract/`. `simplex build` is clean and all 27 tests pass (`simplex test --no-simplex`, 27 of 27). I did not run `--fuzz`, and regtest is unavailable here.

**Interface**
- **Selector:** the witness `SELECTOR` is `Either<Either<(),()>, Either<Either<(u64,u64),u64>, u64>>`. The branches are `Left(Left)` accept, `Left(Right)` cancel, `Right(Left(Left((d,x))))` partial repay, `Right(Left(Right(d)))` full repay and `Right(Right(d))` liquidate.
- **Parameters:** `COLLATERAL_ASSET`, `COLLATERAL`, `PRINCIPAL_ASSET`, `PRINCIPAL`, `RATE_BPS`, `EXPIRATION`, `BORROWER_NFT`, `LENDER_NFT`, `PRINCIPAL_HASH`, `LENDER_ACTIVE`, `LENDER_FINAL`, `FEE_ACTIVE`, `FEE_FINAL`.
- **Layout:** `simf/contract.simf` holds only `main`. Each spending path is a function in `simf/branches/loan.simf`. The helpers are in `simf/lib/math.simf`, `state.simf` and `vault.simf`.
- **Arithmetic:** `M`, `I`, `T`, `Q` and `U` are implemented as specified.
- **State script:** `S(a,d)` is built from the `tapleaf_hash`, `tapdata_init`, `build_tapbranch` and `build_taptweak` jets.
- **Vault algorithm:** it follows your description, including no protocol-vault checks once `protocol_paid >= Q(I)`.
- **Burn:** an output counts as a burn when `output_null_datum(i,0)` is `Some` and the output carries the same NFT asset and amount one.

**What the tests ran**
- **Branch coverage:** every branch has an accepting case, and each requirement has a rejecting case. That includes wrong assets, amounts, scripts and indices, missing outputs and bad `x`/`d` bounds.
- **Time:** the liquidation lock is accepted at exactly `E` and rejected at `E-1` and when all sequences are final. A time-based locktime is rejected as a height, and repayment is accepted after expiry.
- **Vaults:** the paid==0 case, the lender-input case with a finalized protocol vault, and the case where both vaults are still active.
- **Rounding:** two 5,000 partial installments are each accepted, but the resulting state (c=909,092, d=100,000) then fails the next validation, because collateral plus `U(10,000)` comes to 1,000,001 instead of 1,000,000.
- **Edge cases:** a zero denominator with `P=0, R=0` accepts a full repay with `d=0`. A product overflow in `I`, and a `T` overflow, both reject.
- **Independent check:** the tests recompute `S(a,d)` in Rust. They use Elements-tagged hashes and secp256k1 tweaking, and this matches the native jets.

Every `pub fn` in `simf/lib/` has a direct test in `tests/helpers.rs`, except `assert_current_index`, `assert_input` and `assert_output`. `apply_vaults` and `validate_collateral` are exercised through the branch tests rather than called directly.

**Limitations and notes**
- Importing a lib module pulls in all the parameters it uses, so helper tests must supply them.
- A bare `OP_RETURN` with no data push is not a burn, because `output_null_datum(i,0)` is `None` for it.
- Because only the first push is checked, anything after it is unconstrained.
- Test params use my own placeholder assets and scripts, not the sample keys A, B and C. The contract takes all of its configuration through parameters.
- As you specified, the contract does not check collateral payout destinations, time on repayment, or any deadline.
- Host mismatch: the host builds the partial release as `floor(x*current_collateral/current_debt)`. The predicate requires `c - U(x)` with `U(x)=floor(x*C/T)`. After earlier rounding these two can differ, so a host-built partial repayment can be rejected here. The rounding test shows how the predicate's own state can drift. I did not change either side.