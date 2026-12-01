The covenant is not finished. The full 17-branch, 8-slot policy is in `contract/simf/contract.simf`, but it does not compile, and I wrote no acceptance or rejection tests, so nothing has been validated.

**Blocker:** `safe_multiply` needs a u64×u64→u128 product whose high 64 bits are zero, then the low 64 bits as a `u64`. `jet::multiply_64` returns `u128` (`jet::full_multiply_64` also returns `u128`), and I found no native jet to split it or compare it. The compiler rejects `let (hi, lo): (u64, u64) = jet::multiply_64(a, b);` at `simf/contract.simf:43`. The diagnostic stops at the first error, so later errors are unknown. I did not substitute a weaker multiply.

**Project state (`contract/`):**
- Created with `simplex init contract` (Simplex 0.3.0).
- `simf/contract.simf`: parses. Witnesses are `SLOT`, eight RT blinding factors (`IN_YR_ABF/VBF`, `IN_NR_ABF/VBF`, `OUT_YR_ABF/VBF`, `OUT_NR_ABF/VBF`), `ORACLE_SIG`, `OUTCOME`, `TOKENS_BURNED`, `BURN_TOKEN_ASSET`, `PAIRS_BURNED`, `PAD_A`–`PAD_X`, and `BRANCH`. Parameters are `CA`, `YES`, `NO`, `YR`, `NR`, `CPT`, `E`, `ORACLE_PK`. The branch selector is a nested `Either` tree with unit leaves, matching the given L/R paths.
- `tests/diagnose.rs`: the compiler-probe test from the skill, which reports line-numbered errors.
- `tests/p2pk_test.rs`: the initializer's dummy `todo!()` scaffold is still present, and I did not remove it.
- `src/artifacts/` does not exist because `simplex build` fails.

**Jets confirmed from compiler diagnostics:** `tapdata_init`, `tapleaf_hash`, `tap_env_hash`, `build_tapbranch`, `build_taptweak`, `input_amount`/`output_amount` (returns `(asset, value)` pair, each `Either` confidential/explicit), `input_asset`/`output_asset`, `issuance_asset_amount`/`issuance_token_amount` (`Option<Option<…>>`), `issuance_entropy` (`Option<Option<u256>>`), `generate`, `hash_to_curve`, `gej_ge_add`, `gej_add`, `gej_normalize` (returns `Option<(u256,u256)>`), `fe_square_root`, `eq_1` (returns bool), `current_index`, `current_script_hash`.

**Interpretations I chose, to review:**
- `n` in branches 1 and 3 is the explicit issuance amount of input 0, and input 1 must match it.
- `c` is the explicit amount of the named input; "CA" without an amount means asset-only (branches 5, 8, 12).
- Oracle outcome must be `0` or `1`; other bytes are rejected because they map to no slot. This is a check you did not state.
- `output_amount` tuple order is inferred from type errors, not from documentation.

**Not verified:** the parity convention, the `tapdata_init` leaf construction, and the RT commitment checks all compile only once the multiply blocker is resolved. The fixture in `skill/assets` is single-input/single-output and cannot build this multi-input confidential environment, so a new test environment would be needed.

**To finish:** either supply the u128 split/compare jet name or a non-stub way to compute the product's low 64 bits, or confirm the intended safe-multiply semantics. Then I can fix the remaining diagnostics, run `simplex build`, and write the acceptance and rejection tests.