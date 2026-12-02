I built the five-branch option covenant and compiled it with `simplex build` (no errors). All 21 tests pass under `simplex test --no-simplex --show-output`: every branch has at least one passing spend, and each listed requirement has at least one test where breaking it gets the spend rejected. I didn't run fuzz tests or anything on regtest.

## Interface
**Parameters** (fixed when the program is built): `START_TIME:u32`, `EXPIRY_TIME:u32`, `COLLATERAL_ASSET`, `SETTLEMENT_ASSET`, `OPTION_ASSET`, `GRANTOR_ASSET`, `OPTION_REISSUANCE_TOKEN`, `GRANTOR_REISSUANCE_TOKEN` (all `u256`), `COLLATERAL_PER_CONTRACT:u64`, `SETTLEMENT_PER_CONTRACT:u64`.

**Witness:** one value, `PATH`, of type `Either<Either<Funding, Either<Exercise, Settlement>>, Either<Expiry, Cancellation>>`:
- Funding: `(u64, u256 ×8)`, in the order given in the request
- Exercise: `(bool, u64, u64, u64)`
- The other three: `(bool, u64, u64)`

**Files:**
- `contract/simf/contract.simf`: only `main`, which picks the branch.
- `simf/branches/{funding,exercise,settlement,expiry,cancellation}.simf`: one file per branch.
- `simf/lib/`:
  - `math.simf`: `exact_ratio`, using the native `div_mod_64`.
  - `outputs.simf`: the shared withdrawal helper, the burn check (`output_null_datum(i,0)` is `Some`, plus an explicit asset and amount), and the choice of output position with or without change.
  - `reissuance.simf`: the token check. It accepts either an explicit token ID with amount 1, or confidential commitments rebuilt from the witness blinding factors and compared with `gej_normalize`, `decompress` and x-equality, where y may match either sign.
- Standard-library functions are used for reading explicit assets, amounts and scripts, for the equality asserts, and for the OP_RETURN and field-equality helpers.

## What the tests check
Tests are in `contract/tests/option_test.rs`.
- **`exact_ratio`:** a division with remainder fails, a wrong quotient fails, `(0,0,0)` passes, `(5,0,0)` and `(0,0,1)` fail, and `u64::MAX` works.
- **Funding:**
  - Accepted at input index 0 and at 1; rejected at index 2.
  - Rejected for a wrong token ID or amount at any of the four token positions, for each of the four script equalities, for a missing or unequal issuance amount, for a wrong collateral asset, a non-exact or wrong quotient, a wrong settlement witness, wrong output 3 or 4, or a missing output.
  - Option/grantor output scripts can be anything and extra outputs are allowed.
- **Confidential tokens:**
  - Real commitments built with `elements` are accepted, which shows `hash_to_curve` matches the native asset generator.
  - Commitments with the y sign flipped are also accepted.
  - Rejected: a wrong asset or value blinding factor, input and output blinding factors swapped, the wrong token, a value of 2, and an explicit value mixed with a confidential asset.
- **Cancellation, exercise, settlement claim and expiry reclaim:**
  - Each is accepted both with change and without change. Zero change is accepted.
  - The input asset is not compared, and burns with or without a payload are accepted.
  - Exercise is still accepted after `EXPIRY_TIME`.
  - Rejected for:
    - running at input index 1
    - a wrong change script, amount or asset
    - withdrawing more than the input holds
    - a ratio or quotient that doesn't match
    - a burn that isn't OP_RETURN, or has the wrong amount, asset or position
    - a no-change withdrawal that doesn't equal the input amount
    - a wrong settlement output script, amount or asset
    - a lock time one below the required value, a height-type lock time, or all input sequences final
    - expiry reclaim at `START_TIME`
- **Branch choice:** a witness for one branch is rejected on another branch's transaction.

## Limitations
- This checks only the spending condition. As the request says, it doesn't track a total collateral or settlement balance, doesn't link the branch choices of different inputs, has no upper expiry deadline, and doesn't check fees, counts, destinations or issuance entropy.
- The lock times are lower bounds on the transaction's own lock time, not on the actual chain time.
- `Simplex.toml` doesn't pin a standard-library `tag`. Since that code becomes part of the address, pin a release before deploying.