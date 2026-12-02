The escrow contract builds with `simplex build`, and all 14 tests pass under `simplex test --no-simplex --show-output`.

**Interface** (`contract/simf/contract.simf`, helpers in `simf/lib/auth.simf`)
- The only witness is `PATH`, of type `Either<(Option<Signature>, Option<Signature>, Option<Signature>), Signature>`. There are no params. A, B and C are the fixed literals you gave.
- **`Left((sigA, sigB, sigC))` (cooperation):**
  - Every supplied signature is verified with `bip_0340_verify` over `sig_all_hash`, against A, B and C in that slot order.
  - The count of supplied signatures must be exactly 2, with no time restriction.
  - Any two slots work, and an invalid extra signature rejects.
- **`Right(sig)` (recovery):**
  - It takes only the A signature.
  - It then calls `broken_do_not_use_check_lock_distance(1000)`. The skill documents that jet as the aggregate maximum over all inputs. It is the only jet matching your aggregate rule, and the skill says to use it for exactly this case.
  - The qualifying sequence may be on another input, and there is no check on the current input's age.
- C has no unilateral path. It can sign only as one of the two cooperation signatures.

**What the tests ran** (`tests/escrow_test.rs`)
- **Keys:** the test keys 1, 2 and 3 equal A, B and C.
- **Cooperation, accepted:** all three two-of-three combinations, including with odd versions, locktimes and sequences.
- **Cooperation, rejected:**
  - 0, 1 and 3 signatures.
  - An invalid signature in any slot, including a third one alongside two valid ones.
  - A signature from the wrong key for its slot.
  - A signature made for a different transaction.
- **Recovery boundary:** a sequence of 1000 and above passes, and 999 and 0 fail.
- **Recovery edge cases:**
  - Sequences with bit 31 or bit 22 set don't count.
  - Version 1 fails and versions 2 and 3 pass.
  - The default input sequence `0xfffffffe` fails because bit 31 is set.
  - Another input can satisfy the check while the current input has sequence 0 or bit 31 set.
  - The check takes the maximum over inputs, and the current index can be 1.
- **Recovery signatures:** B, C, invalid or wrong-transaction signatures reject.

One test of mine initially failed. I had expected the default sequence to pass, but the contract was right to reject it, so I corrected the test.

**Limitations**
- Regtest and fuzz tests were not run, because regtest is unavailable.
- I did not install the standard library, since the contract uses only raw jets.
- The aggregate rule rests on the jet's documented behavior. My tests agree with it at the boundaries above.
- Recovery has no deadline: cooperation stays possible after the recovery delay, and any transaction satisfying the rule can spend.