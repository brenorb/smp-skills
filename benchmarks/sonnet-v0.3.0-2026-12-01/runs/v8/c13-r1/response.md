The contract is in `contract/simf/contract.simf`. It builds with `simplex build`, and all 11 tests pass under `simplex test --no-simplex --show-output --no-fail-fast`. Those 11 are the 10 in `tests/contract_test.rs` plus one test that ran from a second test binary. I didn't check which one.

**Interface**
- **Witness:** `SIGNATURE` (`Signature`, 64 bytes). There are no params.
- **Key:** the fixed key `9bef8d55…c9964` is a literal.
- **Signature check:** `T = H(BE32(V) ‖ inputs_hash ‖ output_hash(0) ‖ output_scripts_hash ‖ input_utxos_hash)`. The signature is verified over `H(G ‖ T ‖ E ‖ BE32(i))`. A missing output0 makes the program fail, because `output_hash(0)` is unwrapped.
- **Fee ceiling:**
  - `t` comes from `jet::tx_lock_time()`.
  - `elapsed = t − 1734967235` is a u32 subtraction that rejects on borrow.
  - `ceiling = 1000 + elapsed` is a u64 addition that rejects on carry.
  - The program requires `total_fee(zero asset) < ceiling`. Fees in other assets are not counted.
- **Not added:** the contract has no lock-time commitment, output count, decreasing-change rule or issuance/surjection commitment.

**Validation**
- The tests cover:
  - the fee boundaries at `T0`, `T0+1` and `T0+500`;
  - borrow rejection for lock times below the start, for a height-type lock time, and for lock time 0;
  - a final-sequence transaction, where the effective lock is zero and the spend is rejected;
  - `locktime = u32::MAX` with no overflow, and the ceiling boundary there;
  - a fee paid in a non-zero asset, which is not counted;
  - output0 missing, an invalid signature, a signature from the wrong key, and a plain `sig_all` signature in place of the custom digest.
- A signature over a different transaction is rejected when output0, the output scripts, the inputs, the sequence, the input UTXO amount, the version, the genesis hash or the current index differ.
- A signature over a different transaction is accepted when only the lock time or the amounts in outputs other than output0 differ.
- The expected digest in the tests is computed independently from native environment jets in the test code.

**Limitations**
- The secret for the fixed key is unknown, so signed acceptance tests run on a copy of the source with the key literal replaced by test key 1. One test checks that the original source contains the literal, and the real-key source is shown to reject the test-key signature. I did not run an acceptance test with the real key.
- I didn't run fuzz or regtest tests.
- Effective lock-time behavior relies on `jet::tx_lock_time()`. The tests show it behaves as the spec describes: a lock time below 500000000, or all-final sequences, gives zero.
- The tests don't check ledger validity such as value balance.
- This predicate does not enforce a fee policy beyond the ceiling. Because the signature omits lock time, the spender can choose the lock time (the fee ceiling grows with it).