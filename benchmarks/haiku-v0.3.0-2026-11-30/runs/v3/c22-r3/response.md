The covenant compiles, but the acceptance tests do not pass: 11 of 29 fail, and none of the authorized paths is verified by an executed acceptance test yet. The 18 passing tests are rejection cases that may be failing for the wrong reason, so they are not evidence the policy is enforced.

**Project:** `contract/` (created with `simplex init contract`). The policy is in `simf/contract.simf`; `simplex build` succeeds and `src/artifacts/` is generated. I did not separately inspect `metadata.json`. The fixture is copied unchanged to `tests/common/mod.rs`, and `tests/contract.rs` holds the cases. `skill/` and `toolbox/` are untouched.

**Interface**
- Parameters: `ORACLE_KEY` (Pubkey), `COLLATERAL_ASSET`, `YES_ASSET`, `NO_ASSET`, `YES_RT`, `NO_RT` (u256), `CPT` (u64), `EXPIRY_HEIGHT` (u32).
- Witnesses: `SLOT` (u8), `BRANCH` (a 17-leaf nested `Either` of unit payloads; L/R paths as in the table), eight u256 RT factors (`IN_YR_ABF/VBF`, `IN_NR_ABF/VBF`, `OUT_YR_ABF/VBF`, `OUT_NR_ABF/VBF`), `ORACLE_SIG` (Signature), `ORACLE_OUTCOME` (bool, true = YES), `TOKENS_BURNED`, `BURN_TOKEN_ASSET`, `PAIRS_BURNED`, and `PAD_A`..`PAD_X`.

**Interpretations I chose**
- `n` is not named in the request. I took it as the explicit issuance amount of input 0, which input 1 must match. Output 2 in branches 1 and 3 uses `B(n)`.
- The 24 padding words are checked in twelve equal pairs and otherwise unused.
- "Explicit CA" in branches 5, 8 and 12 means explicit asset CA with an unrestricted explicit amount.
- "Last output fee" is applied literally. Some branches need at least 3–4 outputs for it not to collide with a burn or outcome output.

**Validation results** (`simplex test --no-simplex --show-output --no-fail-fast`): 29 tests, 18 passed, 11 failed.
- All 11 failures are acceptance tests (branches 5, 8, 9, 12, 13, 14, plus one padding control). Each fails with `Jet failed during execution` at the entry check, so the policy's accepting paths are not verified.
- The cause is in my test helper, not confirmed in the contract. The `TapData` leaf formula matches the jet. The `build_tapbranch` and `build_taptweak` jets did not match my BIP341-style computation under five candidate formulas, so my derived `S(s)` is wrong. I removed the diagnostic probe after finding this.
- The rejection tests (wrong slot, wrong branch path, wrong index, non-fee last output, expiry below threshold, final sequence, issuance present, wrong collateral asset, zero remainder, wrong burn script, bad burn asset, bad padding) pass, but most may be rejected by the same entry-check mismatch. They do not yet show the intended per-rule enforcement.

**Limitations**
- **Not executed at all:** branches 1–4, 6, 7, 10, 11, 15–17 need reissuance-token commitments, and the `hash_to_curve` jet cannot be evaluated offline through this fixture. The oracle signature path is therefore also untested.
- **Burn literal:** `cb87…` has no known preimage. The burn tests replace only that literal in a test copy with the hash of `[0x6a]`, which is the approach the testing guide describes.
- **Not done:** no regtest, no consensus-level validation, no program-size or budget measurement.

**Next step:** fix the `S(s)` derivation (most likely `build_tapbranch` or `build_taptweak` semantics) and rerun. The 11 failing acceptance tests should then pass or show a concrete mismatch.