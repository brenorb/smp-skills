I built the escrow in `contract/simf/contract.simf`. It compiles with `simplex build`, and all 13 tests pass under `simplex test --no-simplex --show-output`. I did not run `--fuzz` or regtest.

**Interface**
- **Witness:** `PATH: Either<[Option<Signature>; 3], Signature>`. There are no params, because A, B and C are fixed literals: A is the sender, B the recipient and C the escrow.
- **`Left`, cooperation:** the three slots are for A, B and C in that order. Each supplied signature is checked against `sig_all_hash()`. The contract counts the supplied signatures and requires exactly 2. An invalid signature in any slot rejects, even when two valid ones are present. There is no time check.
- **`Right`, recovery:** one signature from A, plus `jet::broken_do_not_use_check_lock_distance(1000)`. That jet takes the maximum distance over all inputs, as the aggregate rule requires. It returns zero for version below 2 and ignores inputs with bit 31 or bit 22 set. Another input can satisfy it, and there is no age check on the current input.
- **Escrow C:** it has no path of its own. C only counts as one of the two cooperation signatures.
- **Layout:** the signature helpers `count_sig` and `check_sig` are in `simf/lib/auth.simf`. The tests are in `tests/contract_test.rs`.

**What the tests cover**
- **Keys:** the test keys `@PK1`, `@PK2` and `@PK3` match A, B and C exactly, so the tests run against the real literals.
- **Cooperation:** all three valid pairs are accepted, and so is a transaction with version 1 and a final sequence. It rejects 0, 1 and 3 signatures, wrong or swapped keys and an invalid signature in any slot. It also rejects a signature made over a different transaction.
- **Recovery:** it accepts at exactly 1000 and above, and with version 3. It rejects 999, 0 and a sequence whose low 16 bits are zero. It accepts when a different input meets the distance, whether the current input is first or second. It rejects when the only large sequences are disabled or time-based, and it rejects version 0 or 1. It also rejects signatures from B, C or an invalid one, and a signature over a different transaction.
- **Escrow:** C alone cannot spend through either path.

**Limitations**
- Recovery depends on a jet whose name starts with `broken_do_not_use`. The skill says to use it only for this aggregate behaviour, which is what was asked.
- The contract adds no output, asset, fee or input-count checks. Those would be separate protocol rules.
- Cooperation stays possible after the recovery delay.
- The standard library is installed as a dependency, but the contract doesn't import anything from it.