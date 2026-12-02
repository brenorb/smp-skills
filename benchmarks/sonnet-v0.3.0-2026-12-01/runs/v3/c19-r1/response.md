I built the five-branch option covenant at `contract/simf/contract.simf`, and all 13 tests pass under `simplex test --no-simplex --show-output --no-fail-fast`. `simplex build` also succeeds, and `contract.simf` appears in the generated artifacts. Tests ran offline only, with no regtest, so nothing here shows a node accepting these transactions.

## Interface

**Parameters**
- `START_TIME`, `EXPIRY_TIME` (u32)
- `COLLATERAL_ASSET_ID`, `SETTLEMENT_ASSET_ID`, `OPTION_ASSET_ID`, `GRANTOR_ASSET_ID` (u256)
- `OPTION_REISSUANCE_TOKEN_ID`, `GRANTOR_REISSUANCE_TOKEN_ID` (u256)
- `COLLATERAL_PER_CONTRACT`, `SETTLEMENT_PER_CONTRACT` (u64)

**Witness**: a single `PATH` witness of type `Either<Either<Funding, Either<Exercise, Settlement>>, Either<Expiry, Cancellation>>`.
- Funding is `(expected_settlement_amount, 8 blinding factors)`, in the order you specified.
- Exercise is `(change, n, collateral, settlement)`.
- Settlement, Expiry and Cancellation are each `(change, n, amount)`.

**Branch behavior** follows your request, including:
- the withdrawal helper (input 0 only, no input-asset comparison, change at output 0 with no borrow, zero change allowed);
- burn at the specified output positions;
- `exact_ratio` as `div_mod_64` with remainder zero, so a zero denominator passes only for a=0 and n=0;
- the sign-insensitive y comparison for confidential reissuance tokens.

Other decisions:
- **Funding `n`:** it comes from the explicit issuance amount at inputs 0 and 1, since your witness list has no `n`.
- **Funding asset checks:** I read "explicit collateral" and "option/grantor asset" as requiring the matching asset IDs on outputs 2, 3 and 4.
- **Exercise settlement output:** its script must equal the current input's script.

## Validation

- **`tests/contract.rs` (10 tests):** at least one accepted spend per branch, with and without change, and rejections for each requirement:
  - locktime below, at and above the bounds, a final sequence, and height-style locktimes;
  - ratios, overdraw, and change output script, asset or amount;
  - burn amount and asset, a missing output, and executing at the wrong index;
  - funding script, token, issuance and output mismatches;
  - the zero-denominator case, and an extra locktime or output not causing rejection.
- **`tests/confidential.rs` (3 tests):** real secp256k1 Pedersen and generator commitments exercise the confidential reissuance path. It accepts the correct commitments and the negated-y variants, and rejects each wrong blinding factor, a wrong token, a wrong amount, and a mixed explicit/confidential position.

## Limitations

- **Time checks:** `check_lock_time` only accepts locktimes of at least 500,000,000, so a `START_TIME` or `EXPIRY_TIME` below that can never be satisfied. A lock height below 500,000,000 never satisfies either check, and a final sequence disables the lock. None of this proves a node would include the transaction at a given time.
- **Burn check:** the burn check only requires `output_null_datum(i,0)` to return `Some`, as you specified, so I did not pin down which outputs count as burns. My test for a non-OP_RETURN output at a burn position only prints the result and doesn't assert it, so that case is unverified.
- **Nothing beyond your list:** there are no signatures, input/output counts, destination or fee checks, and economic guarantees depend on the other inputs.