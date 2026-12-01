The contract is built and all 18 offline execution tests pass. The project is at `contract/`.

**Contract** (`contract/simf/contract.simf`)

- **Deployment parameters:** `RECIPIENT` (`Pubkey`, must be A) and `SENDER` (`Pubkey`, must be B). The tests instantiate them with the literal keys.
- **Spend witness:** `PATH: Either<(u256, Signature), Signature>`.
  - `Left((preimage, sig))` is completion. It requires `SHA256(preimage) == 0x66687aad…2925` and a BIP340 signature by the recipient over `jet::sig_all_hash()`. It has no time check.
  - `Right(sig)` is cancellation. It requires a valid sender signature over `sig_all_hash()` and `jet::tx_lock_height() >= 1000`.
- The hash literal is fixed in the source. The witness data is not signed or checked beyond what is above.

**Validation**

- `simplex build` exits 0. `src/artifacts/metadata.json` lists `contract.simf` and the Rust binding is generated.
- `simplex test --no-simplex --show-output` ran 18 tests, all passing (`tests/contract.rs`, using the skill's fixture copied to `tests/common/mod.rs`).
  - Completion accepts with the zero-byte preimage and the recipient signature, including with no locktime, a height locktime of 499,999,999, and a time locktime.
  - Completion rejects a wrong preimage, a sender signature, an invalid signature, and an altered transaction.
  - Cancellation accepts a sender signature at height 1000 and above. It rejects height 999, no locktime, a time-based locktime, a final sequence, a recipient signature, an invalid signature, and an altered transaction.
  - Each rejection asserts the failure stage is `execution`.
- The preimage is 32 zero bytes. A test confirms that SHA-256 of 32 zero bytes equals the requested literal. I did not guess it from memory alone.
- Keys A and B are used as literals in the acceptance tests, so a passing signature check confirms the fixture keys match A and B.

**Limitations**

- Completion has no deadline, and cancellation has no upper bound. Either branch stays usable indefinitely. A cancellation spend at height 1000 or higher can happen after completion would have been possible. The contract cannot enforce expiry.
- The predicate constrains no outputs, amounts, asset IDs or destinations. Any transfer destination must be enforced by the transaction or another mechanism.
- The height check uses the transaction-level effective lock height, so another input's sequence can satisfy it. The request asked for this check.
- I did not run `cargo check --offline` separately, since direct Cargo commands are not permitted here. The test run compiles the generated bindings.
- No regtest or node inclusion tests were run.
- I removed the initializer's sample `simf/p2pk.simf` and `tests/p2pk_test.rs`. `Cargo.toml` gained a `hex = "0.4"` dev-dependency, as the fixture requires.