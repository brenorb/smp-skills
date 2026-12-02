The fuzz tests are in `contract/tests/fuzz_swap.rs`, and they pass on this contract in both modes. `simplex test --fuzz` ran 14 of 14 and `simplex test --no-simplex` ran 14 of 14, and `simplex build` succeeds.

I haven't confirmed that the tests fail on a wrong contract. I didn't run any mutated copies of the contract. The contract is saved unchanged as `contract/simf/contract.simf`. I removed the sample contract and test. I copied the skill's fixture unchanged to `tests/common/mod.rs` and added `hex` as a dev-dependency.

**How the tests work**
- **Spec check:** `spec_accepts` is a separate Rust statement of the specification. Each test builds a real transaction, runs the contract on it, and requires the result to match that statement. A contract that accepts a spend the spec rejects, or rejects one it accepts, therefore fails.
- **Fuzz tests:** two seeded random tests run 600 and 200 cases. The 600-case test mixes valid spends with 1–2 random mutations and checks the balance of outcomes. The 200-case test requires every single-field deviation from a valid spend to be rejected.
- **Boundary cases:**
  - A product that just fits in 64 bits, and one that wraps to exactly 0.
  - `u64::MAX` times 2.
  - Underflow, including a wrapped difference.
  - A zero take, a zero price, and taking everything with change set.
  - Executing input index 1.
  - Missing outputs.
  - Extra outputs, and an unconstrained output 1 when there's no change.
  - Confidential asset or value on outputs 0 and 1.
- **Not tested:** a confidential input amount or asset, because I didn't use the fixture's UTXO edit hook.
- **`--fuzz` mode:** this mode only runs tests marked `#[simplex::fuzz]`, so `--fuzz` skipped my plain tests. A small macro at the end of the file wraps each test body in that attribute, so one set of bodies runs under both commands.

The parameters are the BASE, QUOTE, MAKER and PRICE values in the spec. The tests use their own placeholder values for them, with MAKER set to the hash of an arbitrary script.