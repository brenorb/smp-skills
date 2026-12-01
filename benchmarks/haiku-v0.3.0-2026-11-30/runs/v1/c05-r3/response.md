The escrow contract is built and all 20 offline execution tests pass.

**Project:** `contract/` (created with `simplex init contract`). The policy is in `contract/simf/contract.simf`. `simplex build` compiled it, and `src/artifacts/metadata.json` lists `contract.simf` with its CMR. I removed the scaffold's `p2pk.simf` and dummy test.

**Interface**
- Deployment parameters (`param::`, typed `Pubkey`): `SENDER` (A), `RECIPIENT` (B), `ESCROW` (C). The tests instantiate them with the sample literals.
- Spend witness `witness::PATH`, typed `Either<(Option<Signature>, Option<Signature>, Option<Signature>), Signature>`:
  - `Left((sig_a, sig_b, sig_c))` is cooperation. Every present signature is verified against its slot key (A, B, C). Exactly two must be present, with no time restriction.
  - `Right(sig)` is recovery. `sig` must be a valid sender (A) signature, and the aggregate relative-distance check must be at least 1000.
- C appears only in the cooperation branch, so it has no unilateral path.

**Validation** (`simplex test --no-simplex --show-output`: 20 run, 20 passed)
- Cooperation accepts every two-signature pair (AB, AC, BC), including with a final sequence and version 1.
- Cooperation rejects three signatures, one, zero, the escrow key alone, an invalid present signature in any slot (including an extra third one), a signature in the wrong slot, and a transaction altered after signing.
- Recovery accepts distance 1000 or more from the current input or from another input (threshold boundary at 999 and 1001 tested).
- Recovery rejects distance below 1000, version 1, time-based (bit 22) or disabled (bit 31) sequences, a non-qualifying other input, a non-sender or invalid signature, and an altered transaction.

**Implementation choices**
- The aggregate check uses `jet::broken_do_not_use_check_lock_distance(1000)`. The request explicitly asks for the aggregate behavior, which is why I used it. Its name is a warning about the aggregate semantics, not a sign that it is broken. It compiled and the tests confirm its behavior.
- The test fixture's keys `@PK1`–`@PK3` (secrets 1–3) match the sample literals A, B, C. The valid-signature tests would fail if they did not.

**Limitations**
- Test-only fixture keys and a synthetic transaction environment. Nothing was broadcast or tested on a live or regtest chain, so node inclusion and consensus behavior are not verified.
- No expiry: the cooperation branch remains spendable after any time, and recovery has no upper deadline. Timelocks only set lower bounds.
- Because the recovery lock is aggregate, another input's sequence can satisfy it. That is the requested behavior, but it means the sender's own input is not what enforces the delay.
- I could not run `cargo check --offline` directly. The Simplex test run compiled the generated bindings.