The tests pass on this contract: 9 under `simplex test --no-simplex` and 1 under `simplex test --fuzz`. I didn't run them against any mutated contract, so I haven't confirmed they fail on a wrong one.

**Project**
- I created it with `simplex init contract`. I removed `simf/p2pk.simf` and `tests/p2pk_test.rs`.
- Your contract is saved unchanged as `contract/simf/contract.simf`, and `simplex build` succeeds.
- I added `hex = "0.4"` to the dev-dependencies and copied the bundled fixture to `tests/common/mod.rs`. The tests are in `tests/contract.rs`.

**What the tests cover**
- **Fuzz test:** each iteration draws random sender and recipient keys, `TIMEOUT`, preimage (sometimes with a flipped bit), locktime, sequence, signer (including an invalid signature) and outputs. It computes the spec's verdict independently of the contract and fails on any mismatch, in either direction.
- **Two entry points:** the same fuzz loop runs as a normal test with a fixed seed (400 cases) and as a `#[simplex::fuzz]` test with a fresh time-based seed (1500 cases). The seed is printed with `--show-output`, so a failing run can be reproduced.
- **Directed cases:**
  - The recipient spends with the right preimage at any locktime.
  - The recipient is rejected with a wrong preimage, wrong key or invalid signature.
  - The sender spends at and after `TIMEOUT` and is rejected before it.
  - The sender is rejected when the lock is disabled by a final sequence or is time-based (≥ 500,000,000).
  - The sender is rejected with the wrong key or an invalid signature.
  - A signature fails if the outputs change after signing.
  - A spend with an extra input and a different version is accepted.
  - `TIMEOUT` boundaries of 0, 1 and `u32::MAX`.

**Spec interpretation**
My first run failed because I had modelled a disabled lock as always rejecting the sender. The contract treats a disabled or time-based lock as effective height 0, so with `TIMEOUT = 0` the sender can spend even with a final sequence. That matches "effective lock height at least `TIMEOUT`". I changed the test model and added directed cases for it.

**Limits**
- Execution tests inspect transaction fields. They don't prove a node would include a transaction at a given height.
- Regtest is unavailable here, so I ran no funded on-chain spend.
- The test keys come from the fixture, so no real keys or hashes were used.
- The skill doesn't document `--fuzz`. I found `#[simplex::fuzz]` by probing, and the context argument it passes goes unused in my test.