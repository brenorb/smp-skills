The vault is built and all 25 offline execution tests pass.

**Project:** `contract/` (created with `simplex init contract`). The program is `contract/simf/contract.simf`. `simplex build` produced `src/artifacts/metadata.json` with a `contract.simf` entry (CMR `835042a1…0b51e3`, default arguments). I removed the sample `p2pk.simf` and its dummy test.

**Interface**
- No deployment parameters. Keys A, B and C are literals in `main`.
- One witness, `ACTION: Either<Signature, Either<Signature, Signature>>`:
  - `Left(sig)`: inheritance, verified against key A.
  - `Right(Left(sig))`: cold spend, verified against key B.
  - `Right(Right(sig))`: refresh, verified against key C.
- Each signature is BIP340 over `jet::sig_all_hash()`.

**Branch conditions**
- **Inheritance:** `version >= 2`. For the current input, bit31 and bit22 must be clear and `low16 >= 25920`. No aggregate relative-distance jet is used.
- **Cold:** no constraint beyond the signature.
- **Refresh:** `num_outputs == 2`. `output_script_hash(0)` equals `current_script_hash()`. `output_is_fee(1)` is true. There is no check on output0's asset or amount, no fee cap and no fee-asset check.

**Tests** (`tests/contract.rs`, using the bundled fixture copied unchanged to `tests/common/mod.rs`)
- Run with `simplex test --no-simplex --show-output`: 25 run, 25 passed.
- Inheritance: accepts at 25920, 25921 and 65535, and with version 3. Rejects below the threshold, with bit31 or bit22 set, with version 1 or 0, and with wrong or invalid signatures. Also checks that the signature covers the sequence, locktime and outputs.
- Cold: accepts with version 1, various sequences, locktime, output counts and changed outputs. Rejects wrong-key and invalid signatures.
- Refresh: accepts an output0 with changed amount or asset, and a fee of 0 or 98999 with any asset. Rejects a changed output0 script, 1 or 3 outputs, a non-empty output1 script, swapped outputs, and wrong-key or invalid signatures. Checks that the signature covers the outputs.
- A test confirms that the fixture's `pubkey(1..3)` equal A, B and C, so `@SIG1..3` match the literal keys.

**Limitations**
- Only the offline execution fixture was used. No regtest or consensus-level test was run.
- Tests cover explicit outputs only. Confidential output0 or output1 was not tested.
- The cold branch is unrestricted as requested, so key B can spend the vault at any time, including before the inheritance lock is met.
- The inheritance check is a lower bound on the current input's sequence. It does not enforce an expiry or any chain-height or UTXO-age condition.