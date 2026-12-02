I built the escrow in `contract/simf/contract.simf`, and it compiles with `simplex build`. All 11 offline execution tests pass (`simplex test --no-simplex --show-output --no-fail-fast`). They run the real program against real transactions with real BIP340 signatures. Nothing in the requested policy was left out or simplified.

## Interface
- **Keys:** A, B and C are fixed literals in the source, not parameters. There are no deployment parameters.
- **Witness:** one value, `PATH : Either<(Option<Signature>, Option<Signature>, Option<Signature>), Signature>`. All signatures are BIP340 over `jet::sig_all_hash()`.
  - **`Left((sigA, sigB, sigC))` – cooperation.** Each signature that is supplied is checked against its own slot's key (A, B, C in that order), and any invalid one rejects the spend. The number of supplied signatures must equal 2 exactly. There is no time restriction.
  - **`Right(sigA)` – recovery.** Needs A's signature and `jet::broken_do_not_use_check_lock_distance(1000)`. That jet checks the aggregate relative block distance from the shared conventions: the largest low-16-bit distance among inputs with bit 31 and bit 22 clear, or zero if the version is below 2. Per the request, a qualifying sequence on *another* input satisfies it, and the current input's age is not checked.
  - C's key has no path on its own.

## Validation
The fixture's test keys 1, 2 and 3 turned out to be exactly A, B and C (a test checks this), so the tests run the source unchanged.
- **Cooperation:**
  - All three pairs are accepted, including with version 1, a final sequence (`0xffffffff`) or sequence 0.
  - Rejected: 0, 1 or 3 signatures; an invalid signature in any slot, even alongside two valid ones; a wrong key, duplicate key or swapped slot; and a spend whose outputs changed after signing.
- **Recovery:**
  - Accepted at 1000, 1001 and `0xffff`, when bits above the low 16 are set (`0x000103e8`), and with version 3.
  - Rejected at 999 and 0, when the low 16 bits are zero, with the disable bit, the time bit or `0xfffffffe`, with version 0 or 1, with B's, C's or an invalid signature, and with outputs changed after signing.
- **Aggregate:** a final current input plus another input with sequence 1000 or 5000 is accepted. If that other input has 999, the disable bit or the time bit, it is rejected.
- **Paths:** C alone is rejected on both paths, and A's signature alone is rejected on the cooperation path.

## Limitations
- **Recovery delay can come from another input.** This is what you asked for, but it means the 1000-block delay is not tied to how old the escrow UTXO itself is.
- **Jet name.** The aggregate jet is named "broken_do_not_use" in the toolchain because of exactly that behaviour. I used it deliberately, since your spec asks for the aggregate check.
- **No deadline.** Cooperation stays possible after the recovery delay has passed, and recovery has no expiry; timelocks can only set lower bounds.
- **Execution only.** The tests check that the program runs and accepts or rejects correctly; they do not test whether a node would include the transaction, which regtest wasn't available for. Nothing here restricts outputs, amounts or fees.