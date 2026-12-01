The escrow is built, and all 30 execution tests pass.

**Project:** `contract/` (created with `simplex init contract`). The spending program is `contract/simf/contract.simf`. `simplex build` compiled it, and `src/artifacts/metadata.json` lists it under `contract.simf` with CMR `e9372bd9…c760f`. I removed the scaffold `p2pk.simf` and its dummy test, and `Simplex.toml` has the `[build]` section only. Tests are in `tests/contract.rs`, with the bundled fixture copied unchanged to `tests/common/mod.rs`. `Cargo.toml` gained `hex = "0.4"` under dev-dependencies.

**Interface**
- Keys are fixed in the program: A = `sender_key()`, B = `recipient_key()`, C = `escrow_key()`, using the sample literals. There are no deployment parameters.
- Single witness `PATH: Either<(Option<Signature>, Option<Signature>, Option<Signature>), Signature>`.
  - `Left((sigA, sigB, sigC))` is cooperation. Each present slot must verify over `sig_all_hash` against its own key, and the count must equal exactly 2. There is no time restriction.
  - `Right(sig)` is recovery. `sig` must verify under A, and the aggregate relative distance must be ≥ 1000.
- Aggregate distance: 0 if version < 2. Otherwise it is the maximum low-16-bit value over all inputs with bit 31 and bit 22 clear, scanned with `for_while` until `input_sequence` returns `None`. The current input's sequence is not checked, so another input can satisfy the delay.
- C has no branch of its own.

**Validation:** `simplex test --no-simplex --show-output` gives 30 passed, 0 failed. The tests cover:
- Each of the three cooperation pairs accepts.
- One signature, no signatures, and three signatures all reject.
- An invalid present signature rejects even when two others are valid.
- A valid signature in the wrong slot rejects, and so does an outsider's signature.
- Signature coverage of outputs and of the extra input.
- Recovery boundary at 999 / 1000 / 1001 and at 65535.
- Version 0 and 1 reject.
- Disabled and time-based sequences reject, including as other inputs.
- Low-16-bit masking.
- Another input supplies the distance, and the maximum over inputs.
- The current input's age is not checked.
- Wrong signer, invalid signature, and C alone on either path all reject.
- The sample keys match the test secrets 1, 2, 3.

Rejections are asserted to come from program execution, not from witness or fixture errors.

**Limitations**
- Execution-only testing. No regtest funding or spend, and no node consensus validation was run.
- The aggregate scan uses a `u16` loop counter, so it covers at most 65535 inputs.
- Cooperation has no expiry, and recovery has only a lower bound. Nothing enforces a deadline, and the contract cannot read chain height or UTXO age.
- A recovery signature cannot satisfy cooperation: it is one signature there, not two, and the cooperation branch then rejects.