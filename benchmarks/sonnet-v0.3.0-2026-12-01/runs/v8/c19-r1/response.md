I built the five-branch covenant at `contract/simf/contract.simf` and it compiles. All 26 tests pass under `simplex test --no-simplex --show-output`.

## Interface
- **Parameters:** `START_TIME` and `EXPIRY_TIME` (u32). `COLLATERAL_ASSET`, `SETTLEMENT_ASSET`, `OPTION_ASSET`, `GRANTOR_ASSET`, `OPTION_TOKEN` and `GRANTOR_TOKEN` (u256). `COLLATERAL_PER_CONTRACT` and `SETTLEMENT_PER_CONTRACT` (u64). None of them is checked for ordering or positivity.
- **Witness:** a single `PATH` of type `Either<Either<Funding,Either<Exercise,Settlement>>,Either<Expiry,Cancellation>>`. Funding takes `(expected_settlement, 8 blinding factors)`, Exercise takes `(change, n, collateral, settlement)`, and the other three take `(change, n, withdrawal)`.
- **Layout:** `contract.simf` holds only `main` and dispatch. One file per branch is in `simf/branches/`. The shared helpers are in `simf/lib/`: `math`, `outputs`, `withdraw`, `reissuance` and `secp`.
- **Standard library:** I used its getters, asserts, `op_return` and `fe_eq`, and wrote my own helpers only where it had none.
- **Branch logic:** I implemented each branch as specified.

## Validation
- **`tests/contract_test.rs`:** acceptance and rejection tests for all five branches, with and without change. They cover each lock boundary, a final-sequence input and a height-valued locktime failing a time check. They also cover borrow and zero-change cases, a non-index-0 spender and funding at index 1. Other cases are unconstrained scripts and extra inputs, `n=0`, and a zero denominator (`COLLATERAL_PER_CONTRACT=0`).
- **`tests/confidential.rs`:** real Elements generators and Pedersen commitments, with independent input and output blinding factors. These accept, including with the y coordinate negated. They reject wrong blinding factors, a wrong token, an amount other than 1 and mixed explicit/confidential positions.
- **`tests/helpers.rs`:** a direct test of each `pub fn` in `simf/lib/`.
- **Not executed:** `--fuzz` and regtest. Both were unavailable or not needed for these checks.

## Limitations
- `check_lock_time` takes time-valued locks only. Heights below 500000000 fail it, so my sample deployment uses 1.7e9 and 1.8e9. The locks are lower bounds, so no deadline is enforced.
- As specified, the helper does not compare input 0's asset with the nominal asset. Payout destinations and the funding settlement leg are unconstrained.
- The sample keys A, B and C are unused, since the policy has no signatures.
- The confidential tests rely on Elements' generator matching the `hash_to_curve` jet. The tests pass, which confirms that.