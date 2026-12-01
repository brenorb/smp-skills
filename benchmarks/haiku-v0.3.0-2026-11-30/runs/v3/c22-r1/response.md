The covenant is written and compiles, but it is not verified. Six of the acceptance tests fail, and most of the policy has no execution test at all.

**Project:** `contract/` created with `simplex init contract`. The program is in `contract/simf/contract.simf`. `simplex build` exits 0 and generates `src/artifacts`. The skill's fixture is copied unchanged to `tests/common/mod.rs`.

**Interface**
- Parameters: `ORACLE_KEY`, `COLLATERAL_ASSET`, `YES_ASSET`, `NO_ASSET`, `YES_RT`, `NO_RT`, `CPT` (u64), `EXPIRY_HEIGHT` (u32).
- Witnesses: `SLOT` (u8), `BRANCH` (17-leaf nested Either, unit payloads), eight `*_IN_/_OUT_ABF/VBF` u256 factors, `ORACLE_SIG`, `OUTCOME` (u8), `TOKENS_BURNED`, `BURN_TOKEN_ASSET`, `PAIRS_BURNED`, and `PAD_A`–`PAD_X`.
- Each of the 17 branches is its own function with the slot/index restriction, the per-input relations, and the checks listed in the request.

**Validation**
- `simplex test --no-simplex --show-output --no-fail-fast`: 18 tests ran, 12 passed, 6 failed.
- All 6 failures are acceptance tests (branch 5, branch 8, branch 12 variants). Each fails with `Jet failed during execution`. I did not localise the cause. The likely suspect is my test-side S(s) derivation (the `TapData` midstate, `TapBranch` ordering, or the x-only tweak). The contract's own entry check could also be at fault. A debug test to separate the two did not get added, because an edit call failed.
- The 12 passing rejection tests are not reliable evidence yet. Each rejects at the execution stage, and the entry check fails for every transaction until the S(s) issue is resolved. They could be rejecting for that reason.
- No test exercises the confidential reissuance-token commitment checks. Evaluating `hash_to_curve` from the test side needs an evaluator I did not write.

**Limitations and gaps**
- Burn outputs (branches 9, 13, 14, and the burn outputs in 6, 7, 10, 11, 15) need an output script whose SHA256 is `cb87…c9`. I have not found a preimage, so those branches cannot be accepted in a test.
- Branches 1–4, 6, 7, 10, 11, 15, 16 and 17 have no acceptance tests. Their rejections only exercise the slot/index and script checks.
- Branches 9, 13 and 14 have no acceptance tests (burn preimage, above). Branch 9 is also not covered by any test.

**Interpretation choices** (for you to redirect)
- `n` is not a witness in the request. I took it as input 0's explicit issuance asset amount, and required input 1 to match it.
- Commitment `Point` is read as `(parity, x)`, and the parity check is `is_none(fe_square_root(y))`, as specified.
- Branch 5/8/12 "explicit CA with unrestricted amount" means the asset must be explicit CA, and the amount may be anything.
- Branch 6 maps outcome byte 1 to slot 5 and 0 to slot 6. Any other byte rejects.

**Next steps:** resolve the acceptance failure (start with a debug copy of the source that drops the entry check), then add a commitment evaluator and the burn preimage if one exists.