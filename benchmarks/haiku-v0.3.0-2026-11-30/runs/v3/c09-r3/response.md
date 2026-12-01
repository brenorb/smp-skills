The vault is built and all 24 offline execution tests pass. Simplex reports 24 passed and 0 failed.

**Project:** `contract/` (created with `simplex init contract`), with the program at `contract/simf/contract.simf`. `simplex build` exits 0, and `src/artifacts/metadata.json` lists `contract.simf` with CMR `c710c9e503f09e444999252bcba5c96834acc78916e42ca085643fa1fa98b0f5`. The program takes no deployment parameters, so this CMR is the deployed one.

**Interface**
- Witness `ACTION: Either<Signature, Either<Signature, Signature>>`:
  - `Left(sig)`: inheritance, key A (`79be667e…`).
  - `Right(Left(sig))`: cold spend, key B (`c6047f94…`).
  - `Right(Right(sig))`: refresh, key C (`f9308a01…`).
- Every branch runs `jet::bip_0340_verify((key, jet::sig_all_hash()), sig)`.
- Inheritance requires `version >= 2` and a current-input `parse_sequence` result of `Left(d)` with `d >= 25920`. That form rejects bit31 (disabled) and bit22 (time-based), and it ignores other inputs. I used the native parser rather than manual bit masks.
- Cold spend has no further constraint.
- Refresh requires `num_outputs == 2`, `output_script_hash(0) == current_script_hash()`, and `output_is_fee(1) == true`. It places no asset, amount, fee-cap or fee-asset checks.

**Validation (`contract/tests/contract.rs`, 24 tests)**
- Inheritance: acceptance at 25920, 65535 and 25920 with an unrelated bit 20 set. Rejection at 25919 and 0, version 0 and 1, time-based sequences, disabled sequences, wrong or invalid signatures, and a lock on another input only.
- Cold: acceptance with any version, sequence or outputs. Rejection with other keys or an invalid signature.
- Refresh: acceptance with changed output 0 amount and asset and a changed fee amount, and with version 1 and sequence 0. Rejection with one or three outputs, a changed script, a non-fee output 1, a fee in position 0, wrong keys or an invalid signature. A signature made for one output set rejects when executed with changed outputs.
- The fixture checks that the key literals match test secrets 1–3, and rejections are asserted to come from execution.

**Changes outside `contract.simf`**
- Added `[dev-dependencies] hex = "0.4"` to `Cargo.toml`, because the fixture requires it.
- Removed the scaffold `tests/p2pk_test.rs` (`todo!()`).
- The sample `simf/p2pk.simf` and its generated artifact remain.

**Limitations**
- Tests are offline execution tests in the fixture's transaction environment. I did not run regtest or chain inclusion.
- Confidential-output cases for `output_is_fee` are not covered.
- As requested, there is no expiry: the inheritance branch stays spendable after any deadline, and cold spending is unrestricted for anyone holding key B's signature.
- The refresh branch lets output 0 change asset and amount and lets the fee output take any amount, as the request specifies.