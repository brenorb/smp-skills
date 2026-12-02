The vault is built in `contract/simf/contract.simf`. `simplex build` succeeded and `contract.simf` is in `src/artifacts/metadata.json`. `simplex test --no-simplex --show-output` ran 14 tests and all passed.

**Interface**

There are no deployment parameters. Keys A, B and C are literals in the source. The spender supplies one witness, `ACTION: Either<Signature, Either<Signature, Signature>>`.

| Action | Witness | Requirements |
|---|---|---|
| Inheritance | `Left(sigA)` | A signs `sig_all_hash`. Version is at least 2. The current input's sequence has bit31 clear, bit22 clear and low16 at least `25920`. Other inputs are not considered. |
| Cold | `Right(Left(sigB))` | B signs `sig_all_hash`, with no other constraint. |
| Refresh | `Right(Right(sigC))` | C signs `sig_all_hash`. There are exactly 2 outputs. Output0's script hash equals `current_script_hash`. `output_is_fee(1)` is true. |

**Validation**

- **Signing keys:** the sample keys B and C have no known private keys. The tests swap those two literals for test keys 2 and 3 in a copy of the source. A is test key 1, and the tests assert that match.
- **Inheritance:**
  - It accepts at the boundary (`25920`), above it, and with bits 21 and 30 set.
  - It rejects `25919`, versions 0 and 1, bit31 set, and bit22 set.
  - It uses the current input, not an aggregate: it rejects when the executing input is too young while another input is old enough. It accepts when the executing input is old enough while another is disabled.
  - It rejects wrong-key and invalid signatures, and a signature made over a different sequence.
- **Cold:** it accepts with any sequence, version, locktime or outputs, including none. It rejects wrong-key and invalid signatures, and a signature made over different outputs.
- **Refresh:**
  - It accepts with a changed output0 amount and asset, an arbitrary fee amount, a fee in a different asset, version 1, and an extra input.
  - It rejects a changed script, 0, 1 or 3 outputs, a non-fee output1, and a swapped output order.
  - It checks that the script comes from the current input (an executing input with script `53` must match output0).
  - It rejects wrong-key and invalid signatures, and a signature made over different outputs.

**Limitations**

- This is offline execution in the fixture's transaction environment. There is no regtest, so no node consensus or inclusion was tested.
- Not tested: `output_is_fee` rejecting confidential assets or amounts. It is the native jet.
- The sample B and C keys were not exercised with real signatures, as described under Validation.
- The contract does not preserve output0's amount or asset, cap the fee, or limit input counts. You didn't ask for any of these, so refresh alone doesn't guarantee the vault's value stays in the vault.