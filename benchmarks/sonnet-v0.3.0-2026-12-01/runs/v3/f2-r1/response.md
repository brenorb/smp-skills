The 11 tests pass against the contract under `simplex test --no-simplex --show-output`. The `simplex test --fuzz` mode isn't used: the skill doesn't document its API, so I ran seeded randomized tests under `--no-simplex` instead. I haven't mutation-tested them against deliberately wrong contracts.

**Setup**
- I ran `simplex init contract` and replaced the sample `simf/p2pk.simf` and `tests/p2pk_test.rs`.
- The contract is saved unchanged as `contract/simf/contract.simf`. `simplex build` succeeds.
- I copied the fixture to `contract/tests/common/mod.rs` and added `hex = "0.4"` as a dev-dependency.
- The tests are in `contract/tests/vault.rs`. `DEST` is computed in each test as the SHA-256 of a chosen script.

**What the tests cover**
- **Accepted spends:**
  - An exact payment of input 0's amount and asset to `DEST`.
  - Extra inputs and extra outputs after output 0.
  - Any version, locktime or sequence.
- **Rejected spends:**
  - An amount that is off by one, zero or `u64::MAX`.
  - A wrong asset or a wrong script, including an empty or extended script.
  - A correct payment placed at output 1 instead of output 0.
  - No outputs at all.
  - The vault executing at an index other than 0.
  - A payment that matches input 1 or the sum of the inputs instead of input 0.
  - A wrong `DEST` or a double-hashed `DEST`.
  - A confidential asset or amount on the input or the output.
- **Randomized test:** `fuzz_random_spends` runs 150 iterations from a fixed seed with random assets, amounts, scripts and extra inputs and outputs. Each iteration tries one valid spend and five mutations: wrong amount, wrong asset, wrong script, wrong index and payment at output 1.

**`--fuzz` mode:** `simplex test --fuzz` ran 0 tests, because it only picks up `#[simplex::fuzz]` tests. A probe showed those take a `TestContext<FuzzMode>`, but I couldn't find how to get inputs or run a program from it, so I removed the probe.