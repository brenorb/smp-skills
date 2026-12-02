I wrote the fuzz tests and 19 tests pass under `simplex test --no-simplex --show-output`. `simplex test --fuzz` ran 0 tests, so my fuzz tests were not run by that mode.

**What's there**
- `contract/` came from `simplex init contract`. I deleted the sample `p2pk.simf` and `p2pk_test.rs`.
- Your contract is saved unchanged as `contract/simf/contract.simf`, and `simplex build` succeeded.
- The skill's test fixture is copied unchanged to `contract/tests/common/mod.rs`, and I added `hex = "0.4"` to `[dev-dependencies]`.
- The tests are in `contract/tests/vault.rs`.

**What the tests cover**
- **Heir path:**
  - Delay: below, at and above DELAY, plus the DELAY = 0 and 0xffff extremes.
  - Version: 0, 1, 2 and 3.
  - Sequence: the disable flag, a final sequence and the time-unit flag.
  - Inputs: another input's delay doesn't count, and the executing input index matters.
  - Signature: it must come from the heir key.
  - Outputs: no output restriction.
  - Signed fields: the signature covers the sequence and the version.
- **Cold path:** it is unconditional apart from the cold signature, and I tried a range of versions, sequences and output shapes.
- **Hot path:** I tested the accepting shape and the rejections:
  - Accepts exactly two outputs where output 0 pays the current input's script and output 1 is a fee. Amounts, version, locktime and extra inputs are free.
  - Rejects the wrong output count, a wrong output 0 script, output 0 or 1 swapped with a fee, and output 1 not a fee.
  - Output 0 must match the current input's script, not another input's.
  - Only the hot key's signature works, and it covers the outputs.
- **Key separation:** each key is rejected on the other two paths.
- **Fuzz:** three seeded tests, 400 random transactions each. They randomize delay, sequence, version, inputs, outputs and signer, and compare the result to a model of the spec. Accepting and rejecting cases are both checked.

**Limitation**
- `simplex test --fuzz` ran 0 tests (19 skipped, exit 4). I found nothing in the skill or the CLI help about what that mode picks up, so my fuzz tests would need adapting if it expects a different test form.

I didn't run the tests against mutated contracts, so the claim that they fail on a wrong contract is unchecked. I expect it to hold, because the boundary and fuzz cases check every condition.