I created the project, saved the contract unchanged, and wrote the tests. `simplex test --no-simplex --show-output` passes all 12 tests. `simplex test --fuzz` runs none of them.

- **Project:** `simplex init contract` ran, and I removed the sample `p2pk.simf` and `p2pk_test.rs`. The contract is saved verbatim as `contract/simf/contract.simf`. `simplex build` succeeds.
- **Setup:** I copied the skill's test fixture unchanged to `tests/common/mod.rs` and added `hex = "0.4"` as a dev-dependency.
- **Tests:** `contract/tests/contract.rs` holds 9 fixed cases and 3 randomized ones. The random ones use a fixed-seed generator, so failures can be reproduced.

**Fixed cases**
- The sender refund at the timeout boundary: locktime of `TIMEOUT - 1`, `TIMEOUT`, and above.
- A time-based locktime (500,000,000 or more) is rejected.
- A final sequence is rejected, and a timeout of 0 is accepted.
- The recipient claim works at any time.
- The recipient claim is rejected for a wrong preimage (bit flips, zeros, the hash itself) or a wrong signer, including the sender after the timeout.
- Sender equal to recipient.
- Signatures are bound to outputs and inputs.
- Extra inputs and other transaction versions are accepted.
- One non-final input is enough to make the locktime count.

**Randomized cases**
- **Left branch:** random keys, timeouts, locktimes and sequences are checked against a model of the spec: the signer must be the sender, and the effective lock height must be at least `TIMEOUT`.
- **Right branch:** random signers and preimages (including single-bit flips) are checked against the same kind of model.
- **Signature binding:** changing the outputs after signing must be rejected.

- **Mutation check:** I did not run the tests against altered contracts. They should catch a contract that accepts or rejects a spend the spec doesn't, but that is untested.
- **`--fuzz` mode:** the skill documents no fuzz-test format, so my tests are ordinary `#[test]` functions. I did not find a way to make `simplex test --fuzz` run them.
- **Regtest:** it isn't available here, so nothing was tested on a real chain. These tests run the contract on simulated transactions only.