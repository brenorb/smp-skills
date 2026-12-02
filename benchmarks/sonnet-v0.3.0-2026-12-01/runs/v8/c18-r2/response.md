The contract is built at `contract/simf/contract.simf`. All 9 tests pass under `simplex test --no-simplex --show-output`, and `simplex build` was clean.

**Interface**
- **Witness:** `SIGNATURE`, a 64-byte BIP340 signature. There are no parameters.
- **Key:** key A is a literal in the contract, so the spender can't supply it.
- **Message:** the contract rebuilds `H(G‖G‖BE32(V)‖BE32(L)‖E ‖ inputs_hash ‖ input_utxos_hash ‖ output_hash(i) ‖ BE32(i))` from native jets. `i` is `current_index`.
- **Missing output:** `output_hash(i)` is unwrapped, so a missing output at the current index fails the spend.
- **Commitments:** the message adds no other-output, issuance or surjection-proof commitment.

**Validation**
The tests compute the expected message independently from native jets. They cover:
- **Acceptance:** a valid signature is accepted at index 0 and at index 1 (a multi-output transaction).
- **Signature rejections:** key B's signature, an all-zero invalid signature, and a plain `sig_all_hash` signature are all rejected.
- **Missing output:** index 1 with only one output is rejected. This test uses an invalid signature, so it shows the spend fails without a valid signature, but it doesn't isolate the missing-output check.
- **Indexed output:** changing its amount, script or asset is rejected.
- **Inputs:** changing another input's outpoint, sequence, spent amount or spent script is rejected, as is adding an input.
- **Environment fields:** changing version, lock time, genesis hash, current index or the internal key (which changes `E`) is rejected.
- **Uncommitted data:** changing other outputs, including adding one, and adding an issuance on another input are accepted.

**Limitations**
- The nonce and range-proof part of `output_hash` is not tested, because the fixture only builds explicit outputs. The contract uses the native jet, so it should be included.
- Regtest is unavailable, so nothing ran against a real node. I didn't run the fuzz tests.
- The standard library is installed but unused, because the contract needed only raw jets.
- The contract checks the signature and nothing else, as requested. Time locks, output destinations and fees are not checked.