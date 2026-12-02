The vault is built in `contract/simf/contract.simf`. It compiles with `simplex build`, and all 15 tests pass under `simplex test --no-simplex --show-output`.

**Interface**
- There is one witness, `ACTION`, of type `Either<Signature, Either<Signature, Signature>>`.
- `Left(sig)` is inheritance. It checks key A's signature over `sig_all_hash` and then three conditions:
  - Version is at least 2.
  - The current input's sequence is block-based, meaning bit31 and bit22 are both clear. This goes through `parse_sequence`, which rejects the other cases.
  - The low 16 bits of the current input's sequence are at least 25920. Other inputs' sequences are not consulted.
- `Right(Left(sig))` is cold spending. It checks key B's signature and nothing else.
- `Right(Right(sig))` is refresh. It checks key C's signature and three conditions:
  - Output0's script hash equals `current_script_hash`.
  - Output1 satisfies `output_is_fee`.
  - There is no output 2, so there are exactly two outputs.
- Keys A, B and C are literals in the source. The contract has no parameters.
- The code is split into `simf/lib/auth.simf` (signature check) and `simf/lib/policy.simf` (the two policy helpers). `main` only picks the branch.

**Validation**
- Executed acceptances:
  - Inheritance at sequence 25920 and above, including 0xffff and a set bit 16.
  - Cold spending, with arbitrary outputs and locktime, and with no outputs.
  - Refresh, including different assets, amounts and fee, and version 1 with a nonzero locktime.
- Executed rejections:
  - Inheritance rejects sequence 25919, 0, a set bit22, a set bit31, and versions 0 and 1.
  - Inheritance judges the current input, not an aggregate over inputs. A test with `index: 1` shows a short current delay is rejected and a short other input is accepted.
  - Each branch rejects another key's signature, an invalid signature, and a signature over a different transaction.
  - Refresh rejects a changed script, a non-fee output1, a swapped output order, three outputs, one output and none.
  - Refresh compares against the current input's script when that input is not input 0.
- The helpers in `simf/lib/` are also tested directly at their edge values.
- A test confirms that test secrets 1, 2 and 3 produce the sample keys A, B and C.

**Limitations**
- I did not run `simplex test --fuzz` or any regtest, and the tests do not check that the program rejects witness values of the wrong shape.
- Refresh does not preserve output0's asset or amount, and it does not cap the fee or fix its asset. Cold spending is unrestricted. All of this follows your spec.
- Inheritance is a lower bound only. The contract cannot see a UTXO's age, so consensus must enforce the sequence lock.
- I did not install the standard library, because the contract needs only raw jets.