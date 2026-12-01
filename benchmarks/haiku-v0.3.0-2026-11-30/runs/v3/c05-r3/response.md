The escrow is built and all 26 offline execution tests pass.

**Project:** `contract/` (created with `simplex init contract`). The source is `contract/simf/contract.simf`. `simplex build` produced `src/artifacts/metadata.json` with `contract.simf` as an entry, plus its Rust binding. I removed the initializer's sample `p2pk.simf` and `p2pk_test.rs`.

**Interface**
- Keys are fixed literals: A = `79be…1798`, B = `c604…09ee5`, C = `f930…36f9`. There are no deployment parameters.
- Witness `PATH: Either<(Option<Signature>, Option<Signature>, Option<Signature>), Signature>`.
  - `Left((sigA, sigB, sigC))` is cooperation. Each present signature is verified with `bip_0340_verify` over `sig_all_hash` against its slot's key. Exactly two must be present, and a present invalid signature rejects. There is no time check.
  - `Right(sigA)` is recovery. Sender A's signature is verified, and the aggregate relative block distance must be at least 1000.
- The aggregate is computed by a bounded `for_while` over all inputs. Each input's distance comes from `parse_sequence` (block-based locks only, low 16 bits). It is zero when the transaction version is below 2, and the maximum over inputs otherwise. No current-input age check is applied. I did not use the `broken_do_not_use_*` jets.

**Validation** (`simplex test --no-simplex --show-output`: 26 run, 26 passed)
- Cooperation accepts for each valid two-signature pair (AB, AC, BC). It also accepts with version 1, a locktime of 500, and changed outputs.
- Cooperation rejects with 0, 1, or 3 signatures, with an invalid extra or invalid present signature, with signatures in the wrong slot, and with C alone. Changing outputs or locktime after signing also rejects.
- Recovery accepts at sequence 1000 and above, and when another input supplies the delay. It also accepts when the executing input's own sequence is 0, and the aggregate is the maximum across inputs.
- Recovery rejects below 1000 and for version 1. It also rejects time-based (bit 22) and disabled (bit 31) sequences, and A's signature in the wrong slot. Changing the sequence after signing rejects. Only the low 16 bits count as distance.
- Rejections come from the program (the fixture's `rejects()` enforces this).

**Limitations**
- No regtest or fund-and-spend test was run. Results are offline execution in the transaction environment, not consensus validation.
- The aggregate loop uses a `u16` counter, so transactions with more than 65,536 inputs reject. Consensus limits make that unreachable in practice.
- The cooperation path has no deadline, and the recovery lock is a lower bound only, so the cooperation path stays usable after recovery becomes possible. This is as requested.
- The build and tests produced no failures and no errors; I did not inspect compiler warnings beyond the captured output.
- I added `hex = "0.4"` as a dev-dependency for the test fixture.