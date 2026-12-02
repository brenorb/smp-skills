The contract is built at `contract/simf/contract.simf` and compiles with `simplex build`. All 24 tests pass under `simplex test --no-simplex --show-output`. The confidential reissuance-token path is not tested end to end, so that part of the policy is only partly validated.

## Interface
The single witness `PATH` has the selector type `Either<Either<Funding, Either<Exercise, Settlement>>, Either<Expiry, Cancellation>>`.

| Branch | Witness |
| --- | --- |
| Funding | `(expected_settlement_amount, input_option_abf, input_option_vbf, input_grantor_abf, input_grantor_vbf, output_option_abf, output_option_vbf, output_grantor_abf, output_grantor_vbf)` |
| Exercise | `(change, n, collateral, settlement)` |
| Settlement | `(change, n, withdrawal)` |
| Expiry | `(change, n, withdrawal)` |
| Cancellation | `(change, n, withdrawal)` |

- **Parameters:** `START_TIME`, `EXPIRY_TIME`, `COLLATERAL_ASSET_ID`, `SETTLEMENT_ASSET_ID`, `OPTION_ASSET_ID`, `GRANTOR_ASSET_ID`, `OPTION_REISSUANCE_TOKEN_ID`, `GRANTOR_REISSUANCE_TOKEN_ID`, `COLLATERAL_PER_CONTRACT`, `SETTLEMENT_PER_CONTRACT`. There are no ordering or positivity checks on them.
- **Layout:** `contract.simf` holds only `main`. The branches are in `simf/branches/`. The helpers are in `simf/lib/`: `math`, `outputs`, `withdraw` and `confidential`.
- **Policy as requested:** I followed your request for all five branches and the helpers, and added no signatures, counts or destinations. `exact_ratio` is the native `div_mod_64` with remainder zero. The `b=0` case is `(0,a)` and is tested.
- **Funding quantity:** the funding witness has no `n`, so `n` is read from the explicit issuance amount at input 0, and input 1 must match it.
- **Time lock:** `check_lock_time` only passes for lock times of at least 500,000,000, so my tests use `START_TIME` = 500001000 and `EXPIRY_TIME` = 500002000.

## Validation
The tests are in `tests/contract.rs` (17) and `tests/helpers.rs` (7).
- **Branch tests:** each branch has an executed acceptance and rejections for every stated requirement. The cases include:
  - exact ratios and the `b=0` behavior;
  - borrow, zero change, and the change and no-change output layouts;
  - burn outputs (`Some(None)` and a payload, versus a non-null script);
  - wrong assets, amounts and scripts;
  - execution at the wrong input index;
  - time lock edges, height versus time units, and final sequences;
  - no upper expiry cutoff;
  - the withdrawal helper not comparing the input asset.
- **Helper tests:** every `pub fn` in `simf/lib/` has a direct test. For the sign-insensitive commitment comparison I used the generator point with both parities, plus rejection cases.
- **Constructors:** the commitment constructors are checked against the equivalent native jet expressions.
- **Fuzz mode:** I did not run `--fuzz`.

## Limitations
- **Confidential path:** no transaction-level test uses a confidential reissuance token, because the fixture only builds explicit inputs and outputs. I tested the commitment constructors and matcher directly, but not the full branch with real blinded values.
- **Funding script check:** I did not test the funding check that `script(output 2)` equals `script(output 0)` on its own. The rejection test only mismatches the output 2 script, so the test names it with the other script mismatches.
- **Not a full protocol proof:** like any single-input predicate, this one cannot prove the economic guarantees alone. Other inputs and consensus govern everything the request leaves unspecified.