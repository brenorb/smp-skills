The option covenant is in `contract/simf/contract.simf`. It compiles, and all 58 offline execution tests pass (`simplex test --no-simplex --show-output`, exit 0).

**Project:** `scratchpad/bench/runs/v3/c19-r2/contract`
- `simf/contract.simf`: the five-branch program. `simplex build` emits `src/artifacts/metadata.json` and the `contract` binding.
- `tests/contract.rs`: acceptance and rejection tests.
- `tests/common/mod.rs`: the bundled fixture, copied unchanged.
- `Cargo.toml`: added `[dev-dependencies] hex = "0.4"` because the fixture needs it.
- Removed the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs`.

**Interface**
- Parameters: `START_TIME:u32`, `EXPIRY_TIME:u32`, `COLLATERAL_ASSET_ID`, `SETTLEMENT_ASSET_ID`, `OPTION_ASSET_ID`, `GRANTOR_ASSET_ID`, `OPTION_TOKEN_ID`, `GRANTOR_TOKEN_ID` (all `u256`), `COLLATERAL_PER_CONTRACT:u64`, `SETTLEMENT_PER_CONTRACT:u64`.
- Witness `BRANCH` is the nested `Either` from the request. Funding is `(expected_settlement, 8×u256 blinding factors)`. Exercise is `(change, n, collateral, settlement)`. Settlement, Expiry and Cancellation are `(change, n, amount)`.

**Validation (58 tests)**
- Funding: accepts at index 0 and 1. Rejects index 2, non-multiple collateral or settlement, issuance mismatch, missing issuance, token amount 2, wrong token asset, script mismatches, wrong output 3/4 amount or asset, and confidential-with-explicit-amount.
- Cancellation: accepts with change, zero change and no change. Rejects wrong change amount, borrow, a wrapped-difference output, non-multiple collateral, count mismatch, a non-burn burn slot, and execution at index 1.
- Exercise: accepts at `START` with and without change, and after `EXPIRY` with no upper bound. Rejects before `START`, final sequence, bad settlement ratio, and bad script or burn.
- Settlement: accepts at `START` with and without change. Rejects before `START` and bad burn or change.
- Expiry: accepts at `EXPIRY` with and without change, and after `EXPIRY`. Rejects before `EXPIRY`, bad burn asset, and bad ratio.

Rejections are checked to fail at the execution stage, not at compilation, witness parsing or satisfaction.

**Interpretations I chose (please check)**
- Funding output 2 is checked against `COLLATERAL_ASSET_ID`, not just "explicit". Outputs 3 and 4 are checked against the option and grantor asset IDs.
- Funding's `n` is the explicit issuance amount at input 0. Input 1 must match it.
- A burn output is one where `output_null_datum(i, 0)` is `Some`. The output also must carry the explicit asset and amount.
- Cancellation burns option then grantor (outputs 1 and 2, or 0 and 1 without change). Exercise burns option, then pays settlement at input 0's script.

**Limitations**
- The confidential reissuance path has only negative tests: mixed explicit/confidential is rejected, and a commitment not matching the token point is rejected. I did not execute a positive confidential acceptance. The offline fixture cannot compute `hash_to_curve` points, so I could not build valid commitments.
- Time locks are tested only as transaction fields, through the fixture. Chain inclusion, consensus and regtest were not run.
- Nothing else was added beyond the request: no signatures, fee, count or payout checks.