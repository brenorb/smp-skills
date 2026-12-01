The contract compiles, but I could not run any execution tests. The final message opens with that blocker.

**Blocked: the execution tests do not compile against the installed Simplex.** The CLI is Simplex 0.3.0 (simplicityhl 0.9.0), not the 0.0.12 the skill documents. In that version, `TemplateProgram` has no `new`, `parameters()`, or `witness_types()`. `instantiate` takes one argument, and I found no satisfy/execute method on `simplex::program::Program`. I could not get past this with compiler diagnostics alone, so `simplex test --no-simplex --show-output` has zero passing or failing tests. The workspace shows it as a compile failure in `tests/common/mod.rs`.

**Project:** `contract/` in the run directory (`simplex init contract`).

- `simf/contract.simf`: the five-branch covenant. `simplex build` exits 0, and `src/artifacts/metadata.json` lists `contract.simf`, so it is covered and not silently skipped.
- `tests/common/mod.rs`: my harness, adapted from the bundled fixture to covenant outputs, confidential positions, issuance, and lock times. It does not compile yet.
- `tests/contract.rs`: 40 acceptance/rejection cases covering all five branches, change and no-change paths, lock boundaries, final sequence, cancellation borrow, input-index checks, and confidential reissuance commitments. It has never run.

**Interface**

- Parameters: `START_TIME:u32`, `EXPIRY_TIME:u32`, `COLLATERAL_ASSET_ID`, `SETTLEMENT_ASSET_ID`, `OPTION_ASSET_ID`, `GRANTOR_ASSET_ID`, `OPTION_REISSUANCE_TOKEN_ID`, `GRANTOR_REISSUANCE_TOKEN_ID`, `COLLATERAL_PER_CONTRACT:u64`, `SETTLEMENT_PER_CONTRACT:u64`.
- Witness `BRANCH: Either<Either<Funding, Either<Exercise, Settle>>, Either<Expiry, Cancel>>`, where Funding is `(u64, 8×u256)`, Exercise is `(bool,u64,u64,u64)`, and the others are `(bool,u64,u64)`.

**Choices I made where the spec was open**

- Funding checks output 2's asset against the collateral ID, and outputs 3 and 4 against the option and grantor IDs.
- "Issuance asset amounts" at inputs 0 and 1 are read with `issuance_asset_amount`.
- Burn means `output_null_datum(i,0)` is `Some` and the explicit asset and amount match.

**Validation done:** only `simplex build`. No execution tests have run.

**Limitations**

- Nothing is executed. Acceptance and rejection behavior is unverified.
- The confidential commitment checks rely on `hash_to_curve` matching Elements' asset generator. The y-negation branch of the sign-insensitive comparison is not covered by any test.
- Lock-time thresholds are only checked as lower bounds on transaction fields, as specified. Expiry has no upper deadline.
- To unblock: either a Simplex 0.0.12 toolchain matching the skill, or the 0.3.0 API for building a template and satisfying a witness. Then the test harness needs its construction and satisfy calls updated.