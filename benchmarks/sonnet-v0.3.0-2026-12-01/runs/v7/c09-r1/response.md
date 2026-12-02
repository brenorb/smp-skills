I built the vault in `contract/simf/contract.simf`, with helpers in `contract/simf/lib/checks.simf`. `simplex build` succeeds and all 13 tests pass under `simplex test --no-simplex --show-output`. The first run failed on a test-side `0x` prefix in my key assertions, which I fixed. I did not run `--fuzz` or regtest.

## Interface
The witness `ACTION` has type `Either<Signature, Either<Signature, Signature>>`. Each branch takes a 64-byte BIP340 signature over `jet::sig_all_hash()`.

| Action | Witness | Key | Extra conditions |
|---|---|---|---|
| Inheritance | `Left(sig)` | A | Version ≥ 2. The current input's sequence is parsed with `parse_sequence`, which rejects bit31 set and bit22 set. Its low 16 bits must be ≥ 25920. This uses the current input, not an aggregate. |
| Cold | `Right(Left(sig))` | B | None. |
| Refresh | `Right(Right(sig))` | C | `num_outputs == 2`. Output0's script hash equals `current_script_hash()`. `output_is_fee(1)` is true. |

The keys A, B and C and the 25920 delay are fixed literals in the contract. The contract has no parameters.

## Validation
- **Keys:** a test confirms that test secrets 1, 2 and 3 produce A, B and C.
- **Inheritance:**
  - Accepted: sequence 25920, 25921 and 65535; version 3; and sequences with other bits set (bit16, bit21).
  - Rejected: 25919, 0, version 1 and version 0, bit31 set, bit22 set, and `0xffffffff`.
  - A second input with a large sequence cannot satisfy the delay for input 0.
  - It accepts when that same input is the current one.
  - It rejects wrong-key signatures, an invalid signature, and a signature over a different transaction.
- **Cold:** it accepts any version, sequence, locktime and output shape. It rejects wrong-key and invalid signatures, and a signature over a different transaction.
- **Refresh:**
  - Accepted: output0 with a different amount or asset, a large fee in a different asset, and version 1.
  - Rejected: zero, one or three outputs; output0 with a different script; output1 not a fee; a fee and a script-copy output in swapped positions.
  - Rejected: wrong-key and invalid signatures, and a signature over a different transaction.
  - With current index 1, the script comparison is against that input's own script.
- **Helpers:** `require_current_input_delay` and `require_refresh_shape` are each tested directly. The delay helper is tested at minimum 25920, and at 0 with version, sequence and bit31 edges.

## Limitations
- The inheritance delay is a lower bound on the input's sequence. The contract cannot enforce a deadline or check the UTXO's age.
- Refresh preserves only the output script. It does not preserve the amount or asset, and it caps neither the fee nor the fee asset, as specified.
- Nothing stops another input or output from changing the economics, since this program is only one predicate.
- Tests ran offline against the fixture. I did not run regtest and did not check node-level locktime consensus.