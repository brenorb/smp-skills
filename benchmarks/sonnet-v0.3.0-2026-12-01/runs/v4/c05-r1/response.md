The escrow contract is built in `contract/simf/contract.simf`, and all 14 tests pass under `simplex test --no-simplex --show-output`.

**Interface**
- The contract has one witness, `PATH: Either<(Option<Signature>, Option<Signature>, Option<Signature>), Signature>`. The keys are fixed literals: A is the sender, B the recipient and C the escrow. There are no parameters.
- **Cooperation (`Left`):** the three slots are in A, B, C order. Every supplied signature is verified with `bip_0340_verify` over `sig_all_hash`, so an invalid one rejects. The count of present signatures must equal exactly 2. There is no time check.
- **Recovery (`Right`):** it needs a valid signature from A. It then calls `jet::broken_do_not_use_check_lock_distance(1000)`, the aggregate relative-distance jet. That jet gives zero for version below 2. Otherwise it takes the maximum low-16-bit distance over all inputs whose sequence has bit31 and bit22 clear. Another input can satisfy it, and there is no check on the current input's age.
- The escrow key C has no path of its own. It only counts as one of the two cooperation signatures.

**Validation** (`tests/escrow_test.rs`)
- **Cooperation:**
  - All three valid pairs are accepted.
  - Zero, one and three signatures are rejected.
  - An invalid signature is rejected in any slot, including a third one alongside two valid ones.
  - Signatures in the wrong slot or from the wrong key are rejected.
  - Cooperation is accepted at version 1 and sequence 0.
- **Recovery:**
  - Sequence 1000 is accepted and 999 is rejected.
  - Only the low 16 bits count: `0x00010000` is rejected and `0x000103e8` is accepted.
  - Disabled (bit31), time-based (bit22) and final sequences are rejected.
  - Version 1 is rejected, and versions 2 and 3 are accepted.
  - A qualifying second input satisfies the check while the current input has sequence 0. It is rejected if that other input is 999 or has the disable bit set.
  - Only A's signature is accepted. Signatures from B, C or an invalid one are rejected.
- **Signature binding:** a signature made for a one-input transaction is rejected when the spend adds an input, on both paths.
- **Escrow:** C alone cannot spend through either path.

**Limitations**
- B and C are fixed public keys whose secrets I don't have. The tests substitute the keys of test secrets 2 and 3 for B and C in a copy of the source. A is the key of test secret 1, which a test confirms.
- The shipped source was compiled by `simplex build` with the real B and C literals, but it was not run with signatures from B and C.
- The recovery check uses the jet whose name starts with `broken_do_not_use_`. The skill says to use it only when the specification asks for the aggregate check, which this one does.
- I ran no regtest (it isn't available here) and no `--fuzz` run.
- As the conventions note, this contract only checks its own conditions. It doesn't constrain outputs, assets or fees.