The option covenant is built and its offline execution tests pass: 38 of 38. Positive coverage is explicit-asset only; the confidential reissuance path is compiled but not execution-tested.

**Project:** `c19-r1/contract` (created with `simplex init contract`)
- `simf/contract.simf`: the five-branch program. `simplex build` succeeds and generates `src/artifacts/contract.rs` and `metadata.json`.
- `tests/contract.rs`: 38 execution tests. I removed the scaffold `p2pk_test.rs`.

**Interface**
- Parameters: `START_TIME`, `EXPIRY_TIME` (u32); `COLLATERAL_ASSET_ID`, `SETTLEMENT_ASSET_ID`, `OPTION_ASSET_ID`, `GRANTOR_ASSET_ID`, `OPTION_REISSUANCE_TOKEN_ID`, `GRANTOR_REISSUANCE_TOKEN_ID` (u256); `COLLATERAL_PER_CONTRACT`, `SETTLEMENT_PER_CONTRACT` (u64).
- Witness `BRANCH: Either<Either<Funding, Either<Exercise, Settlement>>, Either<Expiry, Cancellation>>`.
  - Funding: `(expected_settlement, 8 × u256 abf/vbf)`.
  - Exercise: `(change, n, collateral, settlement)`.
  - Settlement, Expiry, Cancellation: `(change, n, withdrawal)`.

**Validation**
- `simplex build`: exit 0, artifacts generated.
- `simplex test --no-simplex --show-output`: 38 passed, 0 failed.
  - 11 acceptance cases cover cancellation with and without change and with zero change, exercise with and without change, settlement with and without change, expiry at the expiry time, and funding at input index 0 and 1.
  - 27 rejection cases must fail at execution. They cover index and lock-time boundaries, exact-ratio mismatches, change-amount and borrow errors, wrong burn assets, non-null burn outputs, script mismatches, and funding issuance, token, and amount errors.
- I did not run `cargo check --offline` separately; `simplex test` compiled the crate and generated bindings.

**Choices I made where the spec was open**
- Funding derives `n` from the explicit issuance amount at input 0, requires input 1 to match, and checks collateral and output asset IDs explicitly.
- Exercise requires the settlement output's script hash to equal input 0's script hash.
- The explicit issuance read uses `jet::issuance_asset_amount`, with the test fixture setting `asset_issuance.amount`.

**Limitations**
- The confidential reissuance path (asset and value commitments with `hash_to_curve`, `generate`, `scale`, `decompress`, and sign-insensitive y comparison) is compiled but has no execution test. Building valid commitments offline needs Simplicity-specific point computations I did not reproduce, so it is untested.
- The harness uses dummy script bytes and explicit assets only. It checks script hash equality, not real covenant addresses.
- I wrote my own environment builder rather than reusing the single-input fixture unchanged.
- Lock-time checks are transaction lower bounds only. Consensus inclusion and the wider transaction are not validated.