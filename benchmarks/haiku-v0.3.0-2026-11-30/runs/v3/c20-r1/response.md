The contract builds and all 39 offline execution tests pass.

## Project

Created with `simplex init contract` in `c20-r1/contract/`. The contract is `simf/contract.simf`. The sample `p2pk.simf` and dummy test were removed, `Simplex.toml` has the `[build]` section from the reference, and I added `hex = "0.4"` as a dev-dependency for the fixture. Tests are in `tests/contract.rs`, with the bundled fixture copied unchanged to `tests/common/mod.rs`. `skill/` was only read.

## Interface

**Parameters** (fixed at instantiation):
- `COLLATERAL_ASSET`, `PREMIUM_ASSET`, `SETTLEMENT_ASSET`: `u256`
- `COLLATERAL_PER_CONTRACT`, `PREMIUM_PER_COLLATERAL`: `u64`
- `EXPIRY_TIME`: `u32`
- `USER_KEY`: `Pubkey`

**Witnesses:**
- `SELECTOR: Either<(u64, bool), Either<(), ()>>`
  - `Left((c, change))` is swap.
  - `Right(Left(()))` is settlement withdrawal.
  - `Right(Right(()))` is expiry reclaim.
- `USER_SIG: Signature`. It is read on every path but verified only for withdrawal and reclaim.

## Validation

`simplex build` exited 0 and generated `src/artifacts/contract.rs`, with `contract.simf` in `metadata.json`.

`simplex test --no-simplex --show-output` ran 39 tests: 39 passed, 0 skipped. The fixture's `rejects()` asserts that the rejection came from program execution, not from a fixture or encoding error. Coverage:
- **Swap:** both indices, with and without change, zero exchange and zero reserve change, and zero multiplier. Also the high-limb premium check, paired with a multiplier-1 control that accepts the same transaction. Rejections cover settlement mismatch, borrows on each reserve, no-change exact reserves, each output and input field mutated, index 2, and a confidential reserve. Also accepts with an invalid signature and past expiry, and does not compare input asset IDs.
- **Withdrawal:** acceptance, wrong-key and invalid signatures, amount and asset checks, extra settlement UTXOs left untouched, input-0 requirement, and signature coverage of outputs.
- **Reclaim:** the lock boundary (at, after, and before expiry), zero locktime, a height-valued locktime, final sequences, signature checks, the configured user key, amounts, assets, shared script, index 1 acceptance, index 2 rejection, and signature coverage.

## Interpretation choices

- **Settlement asset in swap:** the request gives the swap settlement output only as "quantity `s`". I also required `SETTLEMENT_ASSET` on that output, matching withdrawal.
- **Reserve inputs:** `c_available` is read from input 0 and `p_available` from input 1. Both must be explicit; there is no asset check.
- **Withdrawal:** the signature is verified over `sig_all_hash`, with no time or input-count restrictions.

## Limitations

- Execution tests use the offline fixture only. No regtest or chain inclusion was tested.
- The lock tests check effective transaction lock values inside the execution environment, not node acceptance.
- Other inputs' programs are not run, and the contract does not check the witnesses or branch selections of its paired input, as the request specifies.
- The confidential-value test covers only the collateral reserve input.