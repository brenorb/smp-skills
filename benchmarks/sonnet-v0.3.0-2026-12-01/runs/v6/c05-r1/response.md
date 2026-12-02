I built the escrow in `contract/simf/contract.simf`. It compiles with `simplex build`, and all 11 tests in `contract/tests/contract_test.rs` pass under `simplex test --no-simplex --show-output`.

**Interface**

The program has no deployment parameters. A and B are the sample literals, and C is the third key.

Its single witness, `PATH`, has type `Either<(Option<Signature>, Option<Signature>, Option<Signature>), Signature>`.
- **Cooperation, `Left((sigA, sigB, sigC))`:**
  - Slots are in the order A, B, C.
  - Every supplied signature is verified against `jet::sig_all_hash()`.
  - The count of supplied signatures must equal exactly 2.
  - There is no time check.
- **Recovery, `Right(sigA)`:**
  - A's signature is verified.
  - `jet::broken_do_not_use_check_lock_distance(1000)` then requires the aggregate relative block distance to be at least 1000. It is the maximum over all inputs, so another input can satisfy it, and the current input has no separate check.
  - The jet name is misleading. The skill says to use it only when a spec asks for the aggregate, as this one does.
- **Escrow C:** it has no path of its own. It only counts as one of the two signatures in cooperation.

**Tests run**
- **Keys:** `pubkey(1)`, `pubkey(2)` and `pubkey(3)` equal A, B and C, so the `@SIG1`–`@SIG3` signatures are real signatures for those keys.
- **Cooperation accepts:** each of the three pairs (A+B, A+C, B+C), including with a final sequence of `0xffffffff`.
- **Cooperation rejects:**
  - zero, one or three signatures;
  - swapped slots, wrong keys and `@INVALID` signatures;
  - a valid pair plus an invalid third signature;
  - an unrelated key;
  - a signed transaction that differs from the executed one.
- **Recovery accepts:** sequences of 1000, 1001 and `0xffff`, and a value whose low 16 bits are 1000.
- **Recovery rejects:** sequences of 999 and 0, and `0x00010000`.
- **Recovery sequence flags:** a sequence with bit 31 set or bit 22 set does not count.
- **Recovery version:** version 1 rejects, and versions 2 and 3 accept.
- **Recovery aggregate:**
  - A young current input passes when another input has a distance of at least 1000.
  - Two inputs at 500 each reject, so the check is a maximum, not a sum.
  - Other inputs that are disabled, time-based or too short reject.
- **Recovery signer:** signatures from B, C or `@INVALID` reject, and so does a changed transaction.
- **Escrow C alone:** it cannot spend in either path.

**Limitations**
- I did not run `--fuzz`.
- I did not run regtest, which is unavailable here, so nothing was executed on a node.
- Cooperation stays valid after the recovery delay. I did not add the standard-library dependency, because the contract needs no helpers.
- Neither path checks outputs, assets or fees, as the request specified. This predicate alone does not guarantee where the funds go.