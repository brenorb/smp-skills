All 11 tests pass on the contract as given, and `simplex build` succeeds. `simplex test --fuzz` ran 0 tests, because it only runs Simplex-native fuzz tests and I didn't write any. The tests run under `simplex test --no-simplex --show-output` instead.

**Project**
- I created it with `simplex init contract`.
- The contract is saved unchanged as `contract/simf/contract.simf`.
- I removed the sample `p2pk.simf` and its dummy test.
- I copied the skill's fixture to `contract/tests/common/mod.rs` and added `hex` as a dev-dependency.

**Tests** (`contract/tests/contract.rs`)
- **Fuzz tests:** there are four seeds of 2000 random spends each. A `model()` function transcribes the specification and decides the expected outcome, and the contract must agree with it on every spend.
  - Spends are built valid, then mutated up to twice.
  - The mutations include off-by-one amounts, wrong assets or scripts, a wrong executing index, swapped or missing outputs, a wrong witness, price or flag, and the exact 64-bit product boundary. They also include extra inputs and outputs, version and locktime changes, which must not matter.
  - The tests also check that accepted and rejected spends are both frequent, and that both the change and whole-amount branches are accepted.
- **Fixed cases:** these cover the boundaries:
  - change of zero, taking nothing, and a free price;
  - a product that wraps to 2^64, and `u64::MAX` as the price;
  - change underflow;
  - input 0 must be the executing input;
  - each output field checked separately;
  - confidential asset or amount on the input or outputs.
- **Mutant check:** I temporarily replaced the `is_zero_64(high)` check with a no-op. Five tests failed: all four fuzz seeds and `product_must_fit_in_64_bits`. I then restored the contract and reran the suite, which passed again. I only tried that one mutant.

**Limits**
- The fuzz tests use a fixed-seed generator I wrote, so they are deterministic.
- The execution fixture only simulates the transaction, with no regtest.
- The tests assume the output script hash jet is SHA-256 of the script bytes. The accepting cases pass, which supports that.