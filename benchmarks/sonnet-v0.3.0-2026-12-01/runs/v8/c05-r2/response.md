The escrow contract builds, and all 16 tests pass under `simplex test --no-simplex`. I ran no fuzz tests and no regtest.

**Interface** (`contract/simf/contract.simf`)
- The witness `PATH` is `Either<(Option<Signature>, Option<Signature>, Option<Signature>), Signature>`.
- **`Left((sigA, sigB, sigC))` (cooperation):**
  - Each supplied signature is verified against `sig_all_hash` with the fixed keys A, B and C in that slot order.
  - An invalid signature rejects, even if two other valid ones are present.
  - The number of signatures supplied must equal exactly 2.
  - There is no time check.
- **`Right(sig)` (recovery):** `sig` must verify against A over `sig_all_hash`. The contract then calls `jet::broken_do_not_use_check_lock_distance(1000)`. The skill says to use this aggregate jet only when a specification asks for the aggregate check, and this one does. It takes the maximum over all inputs, so another input can satisfy it. There is no current-input check.
- There is no path where C acts alone.
- The keys are fixed literals in `simf/lib/auth.simf`, with no parameters. The code is split into `simf/branches/cooperate.simf`, `simf/branches/recover.simf` and `simf/lib/auth.simf`.

**What the tests cover**
- The fixed keys match test keys 1 to 3.
- Cooperation accepts AB, AC and BC. It also accepts across versions, sequences and locktimes.
- Cooperation rejects 0, 1 and 3 signatures. It rejects an invalid or wrong-key signature in any slot and a signature moved to the wrong slot. It rejects a signature over a different transaction.
- Recovery accepts distance 1000, 1001 and 65535, and rejects 999 and 0.
- A younger or older current input has no effect, since another input can supply the distance.
- Sequences with bit 31 or bit 22 set don't count as qualifying inputs. Bits 16 to 21 are ignored.
- Version below 2 rejects.
- Recovery needs no locktime.
- Recovery rejects B's signature, C's signature, an invalid signature and a signature over a different transaction.
- A, B and C each have a direct test in `tests/helpers.rs` for the helper functions `count_sig`, `count_all` and the key constants.

**Limitations**
- The jet's name contains "broken_do_not_use". I used it because the request asks for the aggregate semantics. I didn't test its version-below-2 behavior beyond versions 0 and 1 rejecting.
- A and B can cooperate at any time, with no deadline.
- The contract doesn't check outputs, assets or fees. Another input's own program and consensus must supply those guarantees.