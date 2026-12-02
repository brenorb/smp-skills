The escrow contract is built in `contract/simf/contract.simf`. All 12 tests pass with `simplex test --no-simplex --show-output`. `simplex build` succeeds and lists `contract.simf` in `metadata.json`.

## Interface
There are no parameters. A, B and C are fixed as literals in the source. The only spender input is `witness::PATH: Either<[Option<Signature>; 3], Signature>`.
- **Cooperation (`Left`):** the three slots are `[A, B, C]` in that order. Every supplied signature is verified with BIP340 over `sig_all_hash`, and exactly two must be present. This path has no time check.
- **Recovery (`Right(sig)`):** it needs the sender (A) signature and `broken_do_not_use_check_lock_distance(1000)`. That jet is the aggregate check from your conventions. Another input's sequence can satisfy it, and the current input's age isn't checked.
- **Escrow key C:** it only counts as one of the two signatures in cooperation, so it has no unilateral path.

## Validation
- **Cooperation:** the tests accept each of the three valid pairs (A+B, A+C, B+C). They reject 0, 1 and 3 signatures, an invalid signature in any slot (including an invalid extra third one), and keys in the wrong slots. A cooperation spend is accepted with version 1, a final sequence, a disabled sequence and a nonzero locktime. Changing the transaction after signing makes it reject.
- **Recovery boundary:** the tests accept distances 1000, 1001 and 65535, and reject 999 and 0.
- **Recovery version and sequence flags:** version 1 and 0 are rejected, and version 3 is accepted. A disabled sequence (bit 31) or a time-based one (bit 22) doesn't count. Only the low 16 bits count as the distance.
- **Recovery across inputs:** a qualifying sequence on another input satisfies the check, in either input order. The aggregate takes the maximum, so two inputs of 500 reject. Changing the transaction after signing makes it reject.
- **Wrong signers:** recovery rejects B, C and invalid signatures.
- **Escrow alone:** C cannot spend on either path.

## Limitations
- The tests run the program in a simulated Elements transaction environment. They don't test node or consensus inclusion, and regtest wasn't available.
- Lock distances are lower bounds only, so cooperation stays possible after the recovery delay. This is as requested.
- The jet name contains "broken_do_not_use" because it aggregates across inputs. I used it deliberately, since you asked for that behavior.