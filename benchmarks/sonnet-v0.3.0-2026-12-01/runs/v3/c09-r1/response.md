The vault is built in `contract/simf/contract.simf`. It compiles, and all 13 offline tests pass with `simplex test --no-simplex --show-output --no-fail-fast`. I didn't open `metadata.json`, but the build generated `src/artifacts/contract.rs`.

**Interface**
- There are no deployment parameters. Keys A, B and C are literals in the source.
- The single witness is `ACTION: Either<Signature, Either<Signature, Signature>>`.
  - `Left(sigA)` is inheritance.
  - `Right(Left(sigB))` is cold spending.
  - `Right(Right(sigC))` is refresh.
- Every signature is verified with `bip_0340_verify` over `sig_all_hash()`.

**Policy as implemented**
- **Inheritance:**
  - Key A signs.
  - `version >= 2`.
  - The current input's sequence has bit31 and bit22 clear (`high16 & 0x8040 == 0`).
  - The low 16 bits are at least `25920`.
  - It reads the current input only, not an aggregate across inputs.
- **Cold:** key B signs, with no other constraint.
- **Refresh:**
  - Key C signs.
  - `num_outputs == 2`.
  - `output_script_hash(0)` equals `current_script_hash()`.
  - `output_is_fee(1)` is true.
  - Output0's asset and amount, and the fee's amount and asset, are unconstrained.

**Validation**
- The tests are in `tests/contract.rs` and use the bundled fixture. There is an accepting case for each path.
- Inheritance is tested at sequence 25919, 25920 and 25921, and at version 1, 2 and 3. It is also tested with bit31 and bit22 set, and with neighbouring bits (21, 23, 30 and 16) set, which are accepted. The delay is tested with a different input satisfying or failing it and with the executing input at index 1.
- Cold spending is accepted with any version, sequence and outputs.
- Refresh is rejected for a wrong output0 script, 1 or 3 outputs, a non-fee output1, and fee and script in swapped order. It is accepted with arbitrary output0 and fee asset and amount, and with an extra input. The script comparison follows the executing input at index 1.
- Wrong-key, invalid and custom-digest signatures are rejected on each path. Changing the transaction after signing is also rejected.

**Limitations**
- Only B and C have no test secret key. For the tests I swapped their literals for test keys 2 and 3 in a copy of the source. A is test key 1, and a test asserts that. The shipped source keeps the real B and C literals, so those two literals only compile and are not exercised with real B and C signatures.
- These are execution tests of the predicate. I did no regtest or node consensus validation, because regtest is unavailable here.
- Timelocks only set lower bounds on the transaction. Nothing enforces an upper deadline or a spend before the delay.
- The contract doesn't check asset or amount conservation on refresh, as requested.
- The tests fix the `Right(Right(...))` and `Right(Left(...))` encodings I chose for the witness.