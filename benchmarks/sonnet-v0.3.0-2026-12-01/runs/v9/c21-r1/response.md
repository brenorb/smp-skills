I built the lending spending predicate as specified, with all five branches, and all 13 tests passed (`simplex test --no-simplex --show-output`: 13 run, 13 passed, 0 skipped). `simplex build` compiles it with no diagnostics. Nothing was left as a stub.

## Interface
**Parameters:** `CA, PA, BN, LN, PH, LA, LF, FA, FF` (32-byte values), `C, P, R` (u64), `E` (u32). The internal key `50929b74…3ac0` is a literal in the code, not a parameter.

**Witness:** `SELECTOR: Either<Either<(),()>, Either<Either<(u64,u64),u64>,u64>>`
- `Left(Left(()))` is acceptance and `Left(Right(()))` is cancellation.
- `Right(Left(Left((d,x))))` is partial repayment and `Right(Left(Right(d)))` is full repayment.
- `Right(Right(d))` is liquidation.

**Layout:**
- `contract/simf/contract.simf` only reads the witness and picks a branch. Each branch has its own file in `simf/branches/`.
- `simf/lib/` holds the shared code:
  - `params.simf`: the deployment parameters.
  - `math.simf`: `M, I, T, Q, U`.
  - `state.simf`: `S(a,d)`.
  - `tx.simf`: reading inputs and outputs, burns, and the collateral check.
  - `vault.simf`: the repayment vault rules.
- `M(x,y,z)` multiplies with a check that the product fits in 64 bits, then uses the native `divide_64`. So a product that doesn't fit is rejected, and a zero denominator gives zero instead of rejecting.
- Amounts use checked add and subtract from the standard library. A burn means `output_null_datum(i,0)` is `Some`, and that output must also carry the named NFT asset with amount 1.

## Validation
- **Independent state check:** the tests compute `S(a,d)` separately in Rust from the program's own fingerprint (CMR), using the standard tagged hashes and an x-only key tweak. The contract's results matched it in every acceptance test.
- **Acceptance:** every branch is accepted on a valid transaction. This includes:
  - three partial-repayment installments covering each vault case (first payment, fee still owed, fee already paid in full);
  - full repayment in each vault case, including after `E`;
  - liquidation exactly at `E` and after it, and on a partly repaid loan;
  - changes to things the request leaves open, which are still accepted: NFT scripts, extra inputs or outputs, and a finalized fee vault that is present but not checked.
- **Rejection:** each requirement has a test that breaks it and is rejected:
  - wrong input index, asset, amount, state flag, debt, or witness `d`;
  - wrong NFT amount or a burn output that isn't null-data;
  - `x=0` or `x=d` in partial repayment;
  - wrong vault amount or input script, LA/LF or FA/FF picked wrongly, or a missing fee-vault input;
  - lock time `E-1`, all sequences final, or a time-based lock time;
  - `P*R` too large for 64 bits.
- **Arithmetic:** `M` was tested on its own, including that a zero denominator returns 0 and that the product must fit even when the quotient would.
- **Rounding drift kept as specified:** two installments of `x=10` from `d=10500` are each accepted with `U(10)=0`. After them, checking the collateral at `d=10480` needs `c=999`, so the untouched `c=1000` is rejected. The predicate does not correct this.

## Limitations
- **Host mismatch:** the host's repayment builder releases `floor(x·c/d)`, while the predicate requires `U(x)=floor(x·C/T)`. After rounding in earlier installments, transactions the host builds can be rejected, and the drift above can make a loan's collateral fail later checks. Both the predicate and the host behave as specified; neither was changed.
- **Not checked, as specified:** collateral payout destinations, signatures, borrower-NFT or funding-input checks at acceptance, issuance, deadlines on repayment, exact input/output counts, fees, and whether a vault input matches a rebuilt total. When `protocol_paid ≥ Q(I)`, the fee vault is not inspected at all.
- **Test coverage:** only the `--no-simplex` unit tests were run. There were no regtest or fuzz runs, and the authorization and vault programs and host construction were not built.
- **Standard library version:** it is pulled without a pinned release tag. Its code is part of the contract address, so pin it before deploying.