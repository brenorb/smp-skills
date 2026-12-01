The contract is built and all 14 offline execution tests pass.

**Project:** `contract/` (created with `simplex init contract`), with the spending program at `contract/simf/contract.simf`.

**Interface**
- Fixed keys: A, B, C, hard-coded as literals in the program (not parameters). They match test keys 1, 2, 3, which the tests confirm.
- Witness, in slot order:
  - `SIG_A : Option<Signature>`
  - `SIG_B : Option<Signature>`
  - `SIG_C : Option<Signature>`
- Each present signature is verified with `jet::bip_0340_verify((key, jet::sig_all_hash()), sig)` against its own key. Any invalid present signature aborts the program.
- Exactly two slots must be present (`total == 2`). Zero, one, or three present signatures reject, as does two valid plus an invalid third.

**Validation**
- `simplex build` succeeded, and `src/artifacts/metadata.json` contains the `contract.simf` entry with its CMR.
- `simplex test --no-simplex --show-output` ran 14 tests, all passing:
  - Acceptance for each 2-of-3 combination (AB, AC, BC), and acceptance when unrelated fields change (version, locktime, outputs, amounts, sequences, extra inputs, executing index).
  - Rejection for zero, one, and three signatures, for all-invalid signatures, for two valid plus an invalid third in each position, and for signatures made with the wrong key for a slot.
  - Rejection when the signature commits to a different transaction, and a check that the signature covers every input.
- The test helper's `rejects()` only passes when the program itself fails in execution, so these rejections are not witness or fixture mistakes.

**Changes outside the program**
- Added `hex = "0.4"` under `[dev-dependencies]`, as the fixture requires.
- Copied the fixture unchanged to `tests/common/mod.rs`.
- Removed the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs` (the latter was a dummy `todo!()` regtest test).

**Limitations**
- Only the offline execution tests were run. No regtest funding or broadcast test was written or run, so inclusion in a block is not verified.
- The program does not check the number or identity of inputs and outputs, nor any fee or payout destination, since the request did not ask for them.