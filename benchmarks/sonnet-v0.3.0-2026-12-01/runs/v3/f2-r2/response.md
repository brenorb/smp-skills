The 10 tests in `contract/tests/vault.rs` pass against your contract with `simplex test --no-simplex --show-output`. `simplex test --fuzz` ran 0 tests, so I haven't run these through the fuzz mode.

**Setup**
- I created the project with `simplex init contract` and deleted the sample `p2pk.simf` and its test.
- `contract/simf/contract.simf` holds your contract unchanged, and `simplex build` succeeds.
- I copied the skill's fixture to `tests/common/mod.rs` and added `hex = "0.4"` as a dev-dependency.

**What the tests cover**
- **Accepted spends:** exact moves, including amounts 0, 1 and large values.
- **Amount mismatches:** off-by-one in both directions, and zero.
- **Asset mismatches:** one flipped bit in every asset byte.
- **Destination mismatches:** a different output script, every single-bit change to `DEST`, and `DEST` set to a double hash.
- **Only output 0 and input 0 count:**
  - A correct output 1 doesn't rescue a wrong output 0.
  - A transaction with no outputs is rejected.
  - Input 1 matching the output doesn't rescue a wrong input 0.
- **Executing input:** the vault at index 1 is rejected, and index 0 with two inputs is accepted.
- **Confidential values:** confidential output asset or amount, and confidential input asset or amount, are all rejected.
- **Unrestricted parts:** extra inputs and outputs, different versions, locktime and sequence are all accepted.
- **Random comparison:** `fuzz_against_specification` runs 400 seeded random cases and compares each against a model of your specification. Each case has random extra inputs and outputs and up to two random mutations, which can change the amount, asset, output script, `DEST`, input 0 or the executing index.

**Limits**
- I found no fuzz API in the skill, so these are ordinary Rust tests with a fixed-seed generator. I renamed the random test with a `fuzz_` prefix, but `--fuzz` still skips it, so the filter isn't the name.
- I didn't mutate the contract to confirm the tests catch a wrong version.