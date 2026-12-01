The contract is built and all 20 offline execution tests pass.

**Interface** (`contract/simf/contract.simf`)
- Deployment parameters:
  - `RECIPIENT: Pubkey` is A (`79be667e…`).
  - `SENDER: Pubkey` is B (`c6047f94…`).
  - `SECRET_HASH: u256` is `66687aad…2925`.
- Spend witness: `SPEND: Either<(u256, Signature), Signature>`.
  - `Left((preimage, recipient_sig))` is completion.
  - `Right(sender_sig)` is cancellation.
- Completion checks `SHA-256(preimage) == SECRET_HASH`, then verifies the recipient's BIP340 signature over `jet::sig_all_hash()`. It has no time check.
- Cancellation verifies the sender's signature over the same digest, then `jet::check_lock_height(1000)`. That requires effective absolute height ≥ 1000, so a time-based locktime or an all-final sequence is rejected.

**Validation**
- `simplex build` succeeded. `src/artifacts/metadata.json` lists `contract.simf` with a CMR, and the Rust binding was generated.
- `simplex test --no-simplex --show-output` ran 20 tests, all passing (summary: "20 tests run: 20 passed, 0 skipped"). They use the skill's execution fixture, copied unchanged to `tests/common/mod.rs`. They cover:
  - Completion: correct preimage and recipient signature accepted; no time cutoff; wrong preimage, sender signature, stranger signature, invalid signature and altered transaction rejected.
  - Cancellation: sender signature accepted at locktime 1000, 1001 and 499,999,999; rejected at 0, 1 and 999, at a timestamp locktime of 500,000,000, and when all inputs are final; accepted when another input is nonfinal; recipient, stranger, invalid and altered-transaction cases rejected.
  - Fixture sanity: the fixture's keys 1–3 match A, B and C, the 32-zero-byte preimage hashes to the requested target, and a wrong preimage's hash differs from the target.
- Rejections were asserted at the `execution` stage, so they are real predicate failures, not malformed fixtures.

**Choices I made**
- The 32-byte preimage is all zeros. I found this by checking the target hash in a test. It is the only preimage I tested; other preimages that match the target are not covered.
- The sample `p2pk.simf` and dummy `p2pk_test.rs` were removed. `Simplex.toml` was left at defaults.
- `hex = "0.4"` was added under `[dev-dependencies]`, as the skill's fixture requires.

**Limitations**
- Execution tests only. Nothing was broadcast or mined, so I have not shown chain inclusion or consensus acceptance at a specific height.
- The default-argument CMR in `metadata.json` is not the deployed commitment. The deployed address needs instantiation with the literal A, B and target parameters.
- No expiry: the sender can cancel at any height ≥ 1000 for as long as the UTXO is unspent. Completion is also always available to anyone holding the preimage and recipient signature. The two branches therefore race, and this predicate cannot prevent the sender from cancelling after the recipient has the preimage.
- Completing the spend reveals the preimage in the witness.
- Passing this predicate is not a full protocol guarantee; other inputs and ledger consensus still apply.