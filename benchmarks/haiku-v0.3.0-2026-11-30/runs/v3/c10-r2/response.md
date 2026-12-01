The contract is built, compiles, and passes its 7 offline execution tests. However, the acceptance path has not been exercised against the real policy, because no real witness pair exists.

**Project:** `scratchpad/bench/runs/v3/c10-r2/contract`. The spending program is `simf/contract.simf`. `simplex build` succeeded and `src/artifacts/metadata.json` lists `contract.simf`.

**Interface**
- No deployment parameters.
- Witnesses `FIRST: u256` and `SECOND: u256`. Each is a 32-byte value, written as `0x` followed by 64 hex digits.
- No signature, time, output, or asset check. The program never reads transaction fields.
- Accepts exactly when `FIRST != SECOND` and `SHA256(FIRST) == SHA256(SECOND)`, where SHA-256 is applied to the raw 32 bytes.

**Validation** (`simplex test --no-simplex --show-output`: 7 passed, 0 skipped)
- Rejections by the real program, checked as execution failures:
  - identical values (several byte patterns, and under a different transaction);
  - distinct values with different digests (one-bit difference, `0x00…` vs `0xff…`, swapped order).
- Malformed inputs, checked at their own stage:
  - a 1-byte witness fails at `witness`;
  - a missing `SECOND` fails at `satisfaction`.
- Mutant control-flow test: the digest function is replaced by a constant in a copy of the source. Distinct pairs are then accepted and identical pairs rejected. This checks that the acceptance branch is wired, not the real policy.

**Limitations**
- **The real acceptance path is untested.** No practical SHA-256 collision is known, so no distinct pair with equal digests can be supplied. The mutant test is the only acceptance evidence, and it does not validate the real hash rule.
- No regtest or blockchain-inclusion testing was run. The checks are offline transaction-environment execution only.
- The compile diagnostic test from `simplex.md` was not needed because the build succeeded.

**Changes made beyond the contract**
- Removed the sample `simf/p2pk.simf`, its dummy test, and their stale generated copies in `src/artifacts`.
- Added `hex = "0.4"` under `[dev-dependencies]` and copied the bundled fixture unchanged to `tests/common/mod.rs`.
- Chose the witness names `FIRST` and `SECOND`; the request did not name them.