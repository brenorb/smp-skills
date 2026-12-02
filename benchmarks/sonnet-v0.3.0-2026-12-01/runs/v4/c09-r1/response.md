I built the vault in `contract/simf/contract.simf`. It compiles with `simplex build`, and all 9 tests pass under `simplex test --no-simplex`.

**Interface**
- The only witness is `PATH`, of type `Either<Signature, Either<Signature, Signature>>`. All three signatures are over `jet::sig_all_hash()`.
- The three keys are fixed literals, with no parameters:
  - `Left(sig)` is inheritance with key A. It also requires `version >= 2` and that the current input's sequence parses as a block distance of at least 25920. That parse needs bit31 and bit22 clear, and it takes the low 16 bits. Only the current input is checked, not an aggregate.
  - `Right(Left(sig))` is cold spending with key B. It has no other constraint.
  - `Right(Right(sig))` is refresh with key C. It requires exactly 2 outputs, and output0's script hash must equal `current_script_hash`. Output1 must satisfy `output_is_fee`. Output0's asset and amount, the fee amount and the fee asset are not checked.

**Validation**
The tests are in `tests/contract_test.rs`.
- **Inheritance:** accepted at sequence 25920, 25921 and 0xffff, and accepted with version 3 and with irrelevant high bits set. Rejected at 25919, at sequence 0, at version 0 and 1, with bit31 set, with bit22 set, and with a wrong or invalid signature. When another input has a long enough sequence but the current one doesn't, the spend is rejected. With the current index set to that other input, it is accepted. The signature also fails if the transaction changes.
- **Cold:** accepted with version 1, a final sequence, a nonzero locktime and 3 outputs. Rejected with wrong or invalid signatures and when the outputs change after signing.
- **Refresh:** accepted when output0's amount and asset differ, when the fee differs, and with version 1. Rejected when output0's script differs, output1 is not a fee, the outputs are in the wrong order, there are 1 or 3 outputs, or the signature is wrong, invalid or signed over different outputs.

**Limitations**
- The key literals A, B and C appear in the source. The test only checks A against the test key. B and C are checked only as literal text in the source, because they aren't test secrets. Their signing paths therefore use test keys 2 and 3 in the test builds, which means the tests did not use the real B and C literals. In the sample, B and C are not test-secret keys, so the shipped contract is untested against signatures from keys B and C themselves.
- I didn't run `--fuzz` or any regtest.
- `current_script_hash` and `output_script_hash` cover the script only. Refresh does not preserve the asset or amount, as requested.