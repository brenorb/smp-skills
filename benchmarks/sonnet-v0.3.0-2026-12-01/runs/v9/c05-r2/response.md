I built the escrow contract in `contract/`. It compiles with `simplex build`, and all 14 tests ran and passed with `simplex test --no-simplex --show-output`. I did not run fuzz tests or regtest.

## Interface
- **Keys:** A (sender), B (recipient) and C (escrow) are written into the program as fixed values, in `simf/lib/keys.simf`. There are no deployment parameters. These are the x-only keys of test secrets 1, 2 and 3, and a test confirms this.
- **Witness `PATH`:** `Either<(Option<Signature>, Option<Signature>, Option<Signature>), Signature>`.
  - **`Left((sigA?, sigB?, sigC?))` — cooperation** (`simf/branches/cooperate.simf`). Each signature that is present is checked against `sig_all_hash` with its slot's key, and any bad one rejects the spend. Exactly two signatures must be present. There is no time restriction.
  - **`Right(sigA)` — recovery** (`simf/branches/recover.simf`). This needs a valid signature from A, plus `jet::broken_do_not_use_check_lock_distance(1000)`. That jet implements the shared-convention aggregate exactly: it is zero when the version is below 2, and otherwise it takes the largest low-16-bit value among all inputs whose sequence has bit31 and bit22 clear. The current input's own sequence is not checked separately.
- `simf/contract.simf` contains only `main`, which reads the witness and picks the branch. The signature counting is in `simf/lib/auth.simf`.
- The escrow key C can never spend alone: it can only fill one of the two required cooperation slots.

## What the tests show
**Cooperation:**
- **Accepted:** each pair AB, AC and BC. This also holds with version 1, a final sequence or a zero sequence.
- **Rejected:**
  - zero, one or three signatures;
  - an invalid signature in any slot;
  - the right signers in the wrong slots (swapped keys, or a signature from an unrelated key);
  - a transaction that differs from the one signed (changed outputs or an extra input).

**Recovery:**
- **Accepted:** sequences of 1000, 65535 and `0x000103e8`, and version 3.
- **Accepted when another input satisfies the check:**
  - the current input is final and another input has sequence 1000;
  - the largest qualifying value among several inputs reaches 1000;
  - the program runs on input 1 and input 0 has the distance.
- **Rejected:**
  - a distance of 999 or 0;
  - the default sequence `0xfffffffe`;
  - sequences with bit22 set (time units) or bit31 set (disabled);
  - version 0 or 1;
  - several inputs where none qualifies at 1000;
  - a signature from B or C, or an invalid one;
  - changed outputs after signing.
- The absolute lock time does not affect recovery.

## Limitations
- **Another input can unlock recovery.** As the request specifies, the delay check uses the aggregate over all inputs, so any input in the transaction can meet it. This program alone does not prove that its own coin has aged 1000 blocks. The jet's `broken_do_not_use` name reflects exactly this behaviour.
- **Cooperation stays available forever.** It has no time limit, so it still works after the recovery delay has passed. There is no deadline.
- **Only spend authorization is checked.** As requested, the contract does not restrict assets, amounts, where funds go, fees or the number of inputs and outputs.
- **Standard library version is not pinned.** It is pulled from git without a tag, so the program's address depends on the installed library version. That doesn't matter much here, because the contract only uses `add_8` from it.