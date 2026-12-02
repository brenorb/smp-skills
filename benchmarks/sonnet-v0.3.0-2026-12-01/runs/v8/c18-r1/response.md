The contract is written in `contract/simf/contract.simf`. It builds with `simplex build`, and all 10 tests pass under `simplex test --no-simplex --show-output`.

**Interface**
- **Witness:** `SIGNATURE: Signature`, a 64-byte BIP340 signature.
- **Parameters:** none. Key A (`79be667e…1798`) is a literal in the source.
- **Digest:** `H(G ‖ G ‖ BE32(V) ‖ BE32(L) ‖ E ‖ inputs_hash ‖ input_utxos_hash ‖ output_hash(i) ‖ BE32(i))`.
  - Every field comes from a native jet: `genesis_block_hash`, `version`, `lock_time`, `tap_env_hash`, `inputs_hash`, `input_utxos_hash`, `output_hash(current_index)` and `current_index`.
  - `unwrap` on the indexed `output_hash` makes the output required.
- **Check:** `bip_0340_verify((A, digest), SIGNATURE)`. There are no other checks and no other commitments, so other outputs, issuances and output surjection proofs are not committed.

**Validation**
- The tests build the expected digest from raw environment jets, separately from the contract code, and sign it with test secret 1. That key equals A, and a test checks this.
- **Accepted:**
  - A valid signature at index 0.
  - A valid signature at index 1 with three outputs.
  - Changes to other outputs, including adding or removing them.
  - An issuance added to another input.
- **Rejected:**
  - A signature from key 2, an all-zero signature, and a signature over the native `sig_all_hash` instead of this digest.
  - A missing indexed output.
  - A changed amount, script or asset on the indexed output.
  - A changed other input's txid, sequence or spent amount.
  - A changed version, lock time, genesis hash, internal key (`E`) or current index.

**Limitations**
- The test fixture only builds explicit outputs. Nonce, range-proof and surjection-proof sensitivity is not exercised; the contract relies on the native `output_hash` jet to include them.
- `--fuzz` was not run, and regtest is unavailable. The tests only run the program in the fixture's simulated environment.
- Because only the indexed output is committed, other outputs can change after signing. That follows your spec.