The contract is built and all 10 tests pass. `simplex build` exits 0 and `metadata.json` lists `contract.simf`. The tests ran with `simplex test --no-simplex --show-output --no-fail-fast`. One test failed on the first run because my test helper panicked on a missing output. I fixed the helper and reran.

**Contract:** `contract/simf/contract.simf`

**Interface**
- **Parameters:** none. Key A (`79be667e…f81798`) is a literal in the source.
- **Witness:** `SIG`, a 64-byte BIP340 signature (`Signature`).
- **Message:** the contract computes `H(G‖G‖BE32(V)‖BE32(L)‖E‖inputs_hash‖input_utxos_hash‖output_hash(i)‖BE32(i))`.
  - It takes each field from the native jets: `genesis_block_hash`, `version`, `lock_time`, `tap_env_hash`, `inputs_hash`, `input_utxos_hash`, `output_hash(current_index)` and `current_index`.
  - `unwrap(output_hash(i))` rejects if there is no output at the current index.
  - `bip_0340_verify` then checks `SIG` against key A over that message.
- Nothing else is checked: no other outputs, issuances, surjection proofs, locks, counts, assets or fees.

**Validation**
The tests use the bundled fixture and a digest computed independently from the native jets.
- **Accepted spends:**
  - the default transaction;
  - input index 1 with four outputs, signing over output 1;
  - changed other outputs (amount, script, extra and fewer outputs);
  - a different surjection proof on a confidential output 1;
  - a nonzero locktime when signed for that same transaction.
- **Rejected spends:**
  - the wrong key's signature, a `sig_all_hash` signature, and an invalid (zero) signature;
  - no output at the current index (the program itself rejects, not the harness);
  - a change to the indexed output's amount, script, asset, nonce or confidential value, or a signature made for a different index;
  - an added input, or a changed input sequence, amount or script;
  - a changed version, locktime or genesis hash.

**Limitations**
- Test key 1 is the generator point, which is key A, so tests sign with a test secret. I did not check the other fixed keys B and C because the request doesn't use them.
- I didn't run regtest, which is unavailable. This was execution in a simulated transaction environment, not node consensus validation.
- I didn't test issuance changes, and the digest has no issuance commitment.
- Only the surjection proof on output 1 is tested as uncommitted. The indexed output's range proof is not tested on its own: the "confidential value" case changes the value commitment and range-proof bytes are not varied separately.
- The nonce check uses an output with an explicit value and asset, so it exercises the nonce only, not the range proof.
- The predicate has no other-output, economic or fee guarantees.