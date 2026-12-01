The contract compiles and the six offline tests pass. Acceptance is not covered, so the policy is not verified on its positive paths.

## Report

**Project:** `contract/` (created with `simplex init contract`). The spending program is `contract/simf/contract.simf`. `simplex build` succeeds and generates `src/artifacts/contract.rs` and `metadata.json`. `simplex test --no-simplex --show-output`: 6 passed, 0 failed.

**Interface**
- Parameters: `ORACLE_KEY: Pubkey`, `CA`, `Y`, `N`, `YR`, `NR: u256`, `CPT: u64`, `E: u32`.
- Witnesses:
  - `SLOT: u8`
  - `BRANCH`: nested `Either` with unit payloads, path L/R as specified (17 leaves).
  - Eight `u256` factors: `IN_YES_ABF/VBF`, `IN_NO_ABF/VBF`, `OUT_YES_ABF/VBF`, `OUT_NO_ABF/VBF`.
  - `ORACLE_SIG: Signature`, `OUTCOME: u8`, `TOKENS_BURNED: u64`, `BURN_TOKEN_ASSET: u256`, `PAIRS_BURNED: u64`.
  - `PAD_A`…`PAD_X: u256`, with pairs (A=B … W=X) asserted equal.
- Entry checks `S(SLOT) == current_script_hash`, then dispatches to 17 branch functions. Each branch checks its slot and current index.

**Interpretations I chose**
- `n` is not a witness in the spec. I took `n` as the explicit issuance amount of input 0; inputs 1 and 3 must match it.
- The eight factors are per RT identity (YES/NO) × input/output × (abf, vbf). Each RT check uses the matching pair.
- `OUTCOME` must be 0 or 1; any other byte rejects.
- Burn/fee/literal hashes and the internal key are fixed literals.

**Validation**
- Build: passes. Parse errors were caused by nested `Either` closers written as `>>>`; spacing them (`> >`) fixed parsing. Type errors fixed: `<bool>::into`, `<Fe>::into`.
- Tests that pass:
  - All 17 selector paths decode to the witness type and reach execution.
  - Entry script mismatch rejects.
  - Branch index mismatch rejects.
  - Padding mismatch rejects.
  - Invalid oracle signature rejects (branch 6).
  - Wrong slot rejects.

**Limitations (not met)**
- **No acceptance test runs for any branch.** This is the main gap.
- Most rejection tests fail at the entry script check, so they do not isolate the individual branch checks.
- Reissuance-token commitment checks (branches 1–4, 6, 7, 10, 11, 15–17) cannot be satisfied offline: the fixture only evaluates no-argument jets, so `hash_to_curve` and `generate` can't be computed in tests. These branches compile but are untested beyond the early index/slot checks.
- Slot script hashes S(s) need the tapleaf and taptweak computed in the test. I did not write that helper, so I have no positive script fixture.
- The burn hash `cb87…c9` has no known preimage. Positive burn tests would require a copied source with the literal replaced.
- The parity convention, `Point` layout (`(u1, u256)`), and `tapdata_init` midstate are unverified against any expected value. They type-check but are not validated by a passing acceptance test.
- Stale `src/artifacts/p2pk.rs` from the initializer may remain. I removed `simf/p2pk.simf` and the dummy `tests/p2pk_test.rs`.