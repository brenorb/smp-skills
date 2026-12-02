The escrow contract builds, and all 20 tests pass under `simplex test --no-simplex --show-output`. I did not run the `--fuzz` mode or regtest.

**Interface**
- The entry point is `contract/simf/contract.simf`. It holds only `main`, which takes one witness, `PATH`, of type `Either<(Option<Signature>, Option<Signature>, Option<Signature>), Signature>`.
- The three keys are fixed literals: sender A, recipient B and escrow C.
- **Cooperation** (`Left`) takes three optional signatures in the order A, B, C.
  - Every supplied signature is verified over `sig_all_hash`.
  - The number of signatures supplied must be exactly 2.
  - There is no time restriction.
- **Recovery** (`Right`) takes one signature, which must verify under A.
  - It also calls `jet::broken_do_not_use_check_lock_distance(1000)`. That jet is the aggregate check: zero for version below 2, otherwise the maximum low-16-bit distance over all inputs with bit31 and bit22 clear. The skill's `timelocks.md` says to use it only when the spec asks for the aggregate, which this one does.
  - Another input can satisfy the distance, and nothing checks the current input's age.
- C has no path of its own. It only counts as one of the two cooperation signatures.
- Code is split into `simf/branches/cooperate.simf`, `simf/branches/recover.simf`, `simf/lib/auth.simf` and `simf/lib/keys.simf`.

**What the tests ran**
- **Keys:** `pubkey(1)`, `pubkey(2)` and `pubkey(3)` equal A, B and C, so the tests sign with the real keys.
- **Cooperation:**
  - It accepts each of the three pairs (A+B, A+C, B+C).
  - It accepts with sequence `0xffffffff`, with version 1, and with a nonzero locktime.
  - It rejects 0, 1 and 3 signatures.
  - It rejects an invalid signature in any slot, signatures in the wrong slots, and a signature from a key outside the set.
  - It rejects a signature made over a different transaction.
- **Recovery:**
  - It accepts at distance 1000, 1001 and 65535, and when higher sequence bits are set.
  - It rejects at 999, 0, the default disabled sequence and `0xffffffff`.
  - It accepts when only another input carries distance 1000, whether that is input 0 or 1.
  - It rejects two inputs of 600 each, because the check takes a maximum, not a sum.
  - It ignores inputs with bit31 set (disabled) or bit22 set (time-based), and still accepts when a qualifying input sits alongside them.
  - It rejects versions 0 and 1 and accepts version 3.
  - It rejects signatures from B or C, and signatures over a different transaction.
  - It accepts with a nonzero locktime.
- **Helpers:** every `pub fn` in `simf/lib/` has a direct test in `tests/helpers.rs`. I also tested `min_distance`.

**Limitations**
- Recovery uses the jet with "broken" in its name, as the aggregate spec requires. Its behavior is exactly what the tests above show, and no other version of it was compared.
- Nothing checks outputs, amounts, assets or fees, per the request. The cooperation signatures commit to the whole transaction through `sig_all_hash`.
- Cooperation stays available after recovery becomes possible, since the request sets no deadline.
- I did not pin a `tag` for the standard library dependency in `Simplex.toml`, so pin one before deploying a real address.