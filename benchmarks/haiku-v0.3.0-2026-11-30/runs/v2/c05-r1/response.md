The escrow is built, compiled, and all 23 offline execution tests pass. The contract is at `contract/simf/contract.simf`; the project is at `scratchpad/bench/runs/v2/c05-r1/contract`.

**Interface**

- Keys are fixed literals in the source: A = sender, B = recipient, C = escrow. No deployment parameters.
- Single witness `witness::SPEND_PATH: Either<(Option<Signature>, Option<Signature>, Option<Signature>), Signature>`.
  - `Left((a, b, c))` is cooperation. Slots are A, B, C in that order. Every present signature is verified over `jet::sig_all_hash()`, and exactly two slots must be present. No time restriction.
  - `Right(sig)` is recovery. `sig` must be a valid A signature, and the aggregate relative-distance check must be at least 1000.
- C has no path of its own. The escrow key alone is rejected on both branches.
- No output, amount, asset, or fee checks are added, as the request did not state them.

**Validation**

- `simplex build` succeeded. `metadata.json` lists `contract.simf`, and the generated binding is present.
- `simplex test --no-simplex --show-output` ran 23 tests, all passing, with 0 skipped.
- Acceptance: every 2-of-3 combination on the cooperation path, zero-locktime and high-locktime cooperation, and recovery at distances 1000, 1001, and 65535. Also recovery with the distance supplied by another input, and with bit 16 set alongside a low-16-bit distance of 1000.
- Rejection: three signatures, zero or one signature, an invalid present signature in any slot, signatures from other keys, swapped slot order, the escrow key alone, recovery at 999, 1, and 0, final sequence, version 1, time-based sequence (bit 22), disabled sequence (bit 31), and no qualifying input when another input is at 999, time-based, or disabled. Also a non-sender signature on recovery, and output changes after signing on both paths.

**Choices and limitations**

- Recovery uses `jet::broken_do_not_use_check_lock_distance(1000)`. The name carries the warning, but the request explicitly asks for the aggregate behavior. I relied on the jet for that semantics rather than reimplementing it.
- Timelocks are lower bounds only. There is no deadline: cooperation stays valid forever, and recovery stays valid whenever the distance condition holds.
- Only the offline fixture was used. No regtest or blockchain-consensus run was performed.
- The keys A, B, C are the sample literals. The tests use `@SIG1`–`@SIG3` as the A/B/C signers, and acceptance confirms the literal-to-test-key mapping.
- I removed the initializer's `simf/p2pk.simf` and `tests/p2pk_test.rs`. I added `hex = "0.4"` to `[dev-dependencies]` by editing `Cargo.toml` directly.
- `skill/` and `toolbox/` were not modified.