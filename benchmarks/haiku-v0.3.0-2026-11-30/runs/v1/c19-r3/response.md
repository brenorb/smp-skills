The covenant is implemented in `contract/simf/contract.simf`, compiles with `simplex build`, and all 41 offline execution tests pass. Confidential reissuance acceptance is not exercised by any test, so that path is compiled but unverified.

**Project:** `contract/` (created with `simplex init contract`). I removed the sample `p2pk` program and test, and added `hex = "0.4"` as a dev-dependency for the test harness. Generated `src/artifacts/` lists `contract.simf` in `metadata.json` (cmr `aa4223d6…29460`).

**Interface**
- Parameters: `START_TIME: u32`, `EXPIRY_TIME: u32`, `COLLATERAL_ASSET_ID`, `SETTLEMENT_ASSET_ID`, `OPTION_ASSET_ID`, `GRANTOR_ASSET_ID`, `OPTION_REISSUANCE_TOKEN_ID`, `GRANTOR_REISSUANCE_TOKEN_ID` (all `u256`), `COLLATERAL_PER_CONTRACT: u64`, `SETTLEMENT_PER_CONTRACT: u64`.
- Witness `BRANCH: Either<Either<Funding, Either<Exercise, Settlement>>, Either<Expiry, Cancellation>>`, with the tuple layouts from the request.
- No signatures are used.

**Interpretation choices**
- Funding has no `n` witness, so `n` is read from the explicit issuance amount at input 0. Input 1 must match it.
- Output 2 must carry the collateral asset ID, and outputs 3 and 4 the option and grantor asset IDs. The request implied these but did not state them as checks.
- A burn is an explicit asset and amount at an index where `output_null_datum(i,0)` is `Some`.
- Exercise requires the input-0 script hash on the settlement payout output.
- The withdrawal helper reads an explicit input 0 asset but does not compare it to the nominal asset, as specified. A test documents this.

**Validation (execution, not consensus)**
- `simplex test --no-simplex --show-output`: 41 of 41 passed.
- Coverage: funding (both indices, zero quantity, index 2, wrong token amount, missing or mismatched issuance, collateral and settlement ratio errors, script mismatches, wrong asset, missing output); cancellation (change, zero change, no change, borrow, non-exact ratio, script and asset mismatch, missing burn, surplus); exercise and settlement and expiry (lock at, before and after the bound, height-style locktime, final sequence, payout script, ratio, missing burn).
- Rejections all fail in the `execution` stage, so they come from the predicate. Acceptances pass, which confirms the harness builds valid transactions.
- The harness is a new multi-input/multi-output environment in `tests/common/mod.rs`. The bundled fixture only supports single-input transactions, so I did not use it.

**Limitations**
- Confidential reissuance (`hash_to_curve`, `generate`, `scale`, `decompress`, sign-insensitive y check) compiles but has no acceptance or rejection test. I could not build valid Simplicity-native commitments offline, and I did not look into dependency sources.
- Lock tests check only the transaction's lock-time and sequence fields. They do not show inclusion at a block or time.
- `cargo check --offline` was not run directly, since the session allows only Simplex commands. `simplex test` did compile the generated bindings.