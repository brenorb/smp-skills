The vault is built and all 25 offline execution tests pass. Each branch has accept and reject cases.

**Project:** `contract/` in the run workspace, created with `simplex init contract`.
- `simf/contract.simf`: the spending program. `simplex build` produced `src/artifacts/contract.rs` and `metadata.json`.
- `tests/common/mod.rs`: the fixture copied unchanged from the skill.
- `tests/contract.rs`: the 25 tests.
- I removed the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs`.
- I added `[dev-dependencies] hex = "0.4"` to `Cargo.toml`, which the fixture needs. The first run failed without it.

**Interface**
- Witness `ACTION: Either<Signature, Either<Signature, Signature>>`:
  - `Left(sig)`: inheritance, key A.
  - `Right(Left(sig))`: cold spending, key B.
  - `Right(Right(sig))`: refresh, key C.
- Each branch runs `jet::bip_0340_verify((key, jet::sig_all_hash()), sig)`.
- Keys A, B and C are literals in the source. There are no deployment parameters.

**Branch rules**
- Inheritance: `version >= 2`; `current_sequence` bit31 clear and bit22 clear (checked with `and_32`); `rightmost_32_16(sequence) >= 25920`. No relative-distance aggregate.
- Cold: no constraint beyond the signature.
- Refresh: `num_outputs == 2`; `output_script_hash(0) == current_script_hash()`; `output_is_fee(1) == true`. Asset and amount are not checked, and no fee cap or fee asset is set.

**Validation**
- `simplex build`: exit 0, with the contract artifact generated.
- `simplex test --no-simplex --show-output`: 25 run, 25 passed. `rejects()` in the fixture only counts failures at the execution stage, so a rejection is the program's own.
- Inheritance tests cover the 25920 boundary, the 25919 reject, bit31 and bit22 cases, versions 0 and 1, and a two-input transaction. The two-input case confirms only the executing input's sequence counts.
- Cold tests cover acceptance under unrelated version, sequence, locktime and output changes, and reject wrong keys and invalid signatures.
- Refresh tests cover acceptance with changed output0 amount and asset and a different fee asset. Rejections cover one or three outputs, a changed output0 script, a changed input script, a non-fee output1, a swapped fee, wrong keys, and signature coverage of outputs.

**Limitations**
- Tests run only in the offline execution fixture, not on regtest. Nothing was broadcast or checked for chain inclusion.
- Keys are the sample literals A, B and C. The tests sign with secrets 1, 2 and 3, which correspond to those keys.
- Signatures cover the native `sig_all_hash`, which includes the input index and everything else in the transaction. The predicate does not enforce any further policy on the other inputs.
- The contract cannot enforce an upper deadline on inheritance, since it cannot read chain height or time.