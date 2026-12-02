I built the vault in `contract/simf/contract.simf`. It compiles, and all 15 tests pass under `simplex test --no-simplex --show-output`. That run was the only one. I didn't run `--fuzz`, and regtest isn't available.

## Interface
The witness is `ACTION: Either<Signature, Either<Signature, Signature>>`. Only the chosen branch runs, and every signature is a 64-byte BIP340 signature over `jet::sig_all_hash()`.

| Action | Witness | Requirements |
| --- | --- | --- |
| Inherit | `Left(sig)` | Signature by A. Version at least 2. The current input's sequence has bit31 and bit22 clear, and its low 16 bits are at least 25920. |
| Cold | `Right(Left(sig))` | Signature by B and nothing else. |
| Refresh | `Right(Right(sig))` | Signature by C. `num_outputs == 2`. Output0's script hash equals `current_script_hash`. Output1 passes `output_is_fee`. |

The keys A, B and C are the fixed literals you gave, and there are no params. The code is split into `simf/branches/{inherit,cold,refresh}.simf` and `simf/lib/{auth,sequence}.simf`.

## Validation
- **Inherit:**
  - It accepts at 25920, 25921 and 65535, and with version 3. It also accepts when bits 16, 21 or 23 of the sequence are set.
  - It rejects at 25919 and 0, and with version 1 or 0. It rejects with bit31 set, bit22 set, or all bits set.
  - It rejects the default sequence `0xfffffffe`, because bit31 is set.
  - It rejects signatures from B, C or an invalid signature, and when the signed transaction differs from the executed one.
  - It reads the current input only. With a bad current input and a good other input it rejects, and it accepts when the roles are swapped.
- **Cold:** It accepts with any version, sequence, locktime or outputs. It rejects signatures from A or C, an invalid signature, and a signed-transaction mismatch.
- **Refresh:**
  - It accepts with the same script and an explicit fee output. It also accepts with any output0 asset or amount, any fee asset or amount, and version 1.
  - It rejects a changed script, a non-fee output1, and 0, 1 or 3 outputs. It rejects the fee output placed first, bad signatures, and a signed-transaction mismatch.
  - With the current input at index 1, output0 must match that input's script rather than input 0's.
- **Helpers:** `check_sig` and `sequence_ok` each have a direct test in `tests/helpers.rs`.

## Limitations
- By your spec, nothing caps the refresh fee or pins the fee asset or output0's value. Inheritance has no absolute timelock.
- Execution here was in the test fixture's transaction environment. No node enforced consensus, and sequence-based relative locks are not checked against input age.
- I haven't pinned the standard library to a release tag. Before deployment, add one, because the library code is part of the address.