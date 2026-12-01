The vault is built, compiled, and tested. All 23 offline execution tests pass.

**Project:** `contract/` (created with `simplex init contract`). The program is `simf/contract.simf`, and `simplex build` lists it in `src/artifacts/metadata.json`. I removed the scaffold's `p2pk.simf` and dummy test, and added `hex = "0.4"` under `[dev-dependencies]` for the fixture.

**Interface**
- Deployment parameters: `param::HOT_KEY: Pubkey` and `param::COLD_KEY: Pubkey`. The tests use A and B as these literals.
- Spender witness: `witness::SPEND_PATH: Either<Signature, Signature>`.
  - `Left(sig)` is the hot path. It calls `jet::broken_do_not_use_check_lock_distance(1000)`, then verifies `sig` by HOT_KEY over `jet::sig_all_hash()`.
  - `Right(sig)` is the cold path. It verifies `sig` by COLD_KEY over `jet::sig_all_hash()`, with no time check.
- The aggregate distance behavior is the C05 jet, as you asked. It takes the maximum low-16-bit distance over all inputs with bit31 and bit22 clear, and is zero for version below 2.

**Validation**
- `simplex build` succeeded, and `metadata.json` covers `contract.simf`.
- `simplex test --no-simplex --show-output`: 23 passed, 0 failed.
  - Hot accepts: distance exactly 1000 and above; distance taken from another input; the maximum across inputs; low-16-bit extraction.
  - Hot rejects: distance 999 and 0; disabled and time-based sequences, both on the current input and on another input; version 1; invalid signature; cold-key signature; altered transaction.
  - Cold accepts: default, zero, and small sequences; time-based and disabled sequences; version 1; with other inputs present. Cold rejects: invalid signature; hot-key signature; altered transaction.
  - All rejections fail at the `execution` stage, so they are execution failures and not malformed fixtures.
- The positive hot and cold cases only pass if A and B are the x-only keys of fixture secrets 1 and 2. I did not compare them to a computed hash directly.
- I did not run `cargo check --offline` myself, since only the Simplex CLI was permitted. The test run compiles the generated bindings.
- The test run's stderr contained an unexplained `on_after_signing` line. The run reported all tests passing, and I did not investigate it.

**Limitations**
- **Aggregate distance weakens the hot delay.** The check is satisfied by any input in the transaction with sequence distance at least 1000, not the vault input. A hot spend can therefore attach an unrelated aged input to bypass the delay. This is the requested C05 behavior, but it is not a true per-UTXO timelock.
- No output, destination, amount, or fee constraints were added, per the request. Both branches sign the whole transaction digest, so the spend destination is fixed only by the signature.
- Tests are offline execution tests with synthetic Elements transactions. They do not test chain inclusion, consensus, or regtest.