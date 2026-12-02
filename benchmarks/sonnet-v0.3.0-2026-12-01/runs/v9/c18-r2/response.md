I built the contract and all 12 tests passed on the first run (`simplex test --no-simplex --show-output`: 12 run, 12 passed, 0 skipped). `simplex build` also ran without errors.

## Interface
- **Program:** `contract/simf/contract.simf`, a single short file with no parameters and no standard-library imports.
- **Witness:** `SIGNATURE: Signature`, a 64-byte BIP340 signature.
- **Key:** A (`79be667e…f81798`) is written into the program as a fixed value. Nothing about the key comes from the witness.
- **What it checks:**
  1. `i = current_index()`.
  2. `output_hash(i)` must exist; the program rejects if there is no output at index `i`.
  3. The digest is `SHA256(G ‖ G ‖ BE32(version) ‖ BE32(lock_time) ‖ tap_env_hash ‖ inputs_hash ‖ input_utxos_hash ‖ output_hash(i) ‖ BE32(i))`. Every value comes straight from the transaction environment.
  4. `bip_0340_verify((A, digest), SIGNATURE)`.
- It adds no checks on other outputs, issuances or surjection proofs, and no time limits, fees or input/output counts. The lock time is the raw `L`, not the "effective" lock height or time.

## Tests (`contract/tests/contract_test.rs`)
The tests compute the expected digest separately from the contract, using the environment's own values, and then sign it.

**Accepted:**
- Signature by key A: default transaction; input index 0 or 1 of a two-input transaction; version 1 with a time-based lock time, a different genesis hash and all-final sequences; an input with an annex.

**Rejected:**
- Signature by another key (key 2), the all-zero signature, and a valid key-A signature over the standard `sig_all_hash` digest instead of this message.
- No output at the current index (input 2 of 3, but only 2 outputs).
- Sign one transaction, run a changed one, for each covered field:
  - genesis hash, version, lock time (including when all sequences are final), and internal key (changes `tap_env_hash`);
  - another input's outpoint, sequence or annex, or an added input;
  - another spent output's amount, asset or script;
  - the indexed output's amount, asset, script or nonce, at index 0 and at index 1;
  - the same transaction run as input 1 instead of input 0.
- A copy of the program with key 2 instead of A accepts key 2's signature, while the real program rejects it. This shows key A really is the deciding fixed value.

**Accepted, because the request doesn't cover them:**
- Changes to other outputs (amount, script, nonce), the fee output, or an extra output.
- Issuance on the current input or on another input.

## Limitations
- **Range proofs and surjection proofs weren't tested.** The test fixture only builds explicit outputs, so there was no simple way to attach a real range or surjection proof. The contract uses the standard `output_hash(i)`, which includes the range proof and excludes the surjection proof, as the request asks. But no test shows that a changed range proof is rejected or that a surjection proof is ignored.
- Fuzz tests and regtest weren't run (regtest isn't available here).
- This check alone doesn't guarantee the transaction is valid overall. Other outputs, fees and issuances are only constrained by consensus rules and by the other inputs' own programs.