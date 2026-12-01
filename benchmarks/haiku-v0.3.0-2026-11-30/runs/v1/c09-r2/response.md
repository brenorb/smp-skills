The vault is built, and all 30 offline execution tests pass. Everything was run through `simplex` in the project at `c09-r2/contract`.

**Interface**

- Deployment parameters: `KEY_A`, `KEY_B`, `KEY_C` (`Pubkey`). For the requested instance they are the sample literals A, B, C.
- Spend witness: `ACTION: Either<Signature, Either<Signature, Signature>>`.
  - `Left(sig)`: inheritance, signed by key A.
  - `Right(Left(sig))`: cold spend, signed by key B.
  - `Right(Right(sig))`: refresh, signed by key C.
- Every branch checks a BIP340 signature over `jet::sig_all_hash()`.
- Inheritance also requires:
  - `version >= 2`;
  - the current input's sequence to parse as a block-based relative lock (`jet::parse_sequence`), which rejects bit31 and bit22 and leaves the low16 value;
  - that low16 value to be at least 25920.
  - It uses no aggregate check, so other inputs cannot satisfy it.
- Cold spend has no further constraint.
- Refresh requires:
  - `num_outputs == 2`;
  - `output_script_hash(0)` equal to `current_script_hash()`;
  - `output_is_fee(1)` true.
  - It does not constrain output0's asset or amount, and does not cap the fee.

**Validation**

- `simplex build` succeeded. `metadata.json` lists `contract.simf`, and `src/artifacts/contract.rs` was generated.
- `simplex test --no-simplex --show-output`: 30 passed, 0 failed.
  - Inheritance: accepts at the threshold 25920, and above it; rejects 25919, 0, final and disable-bit sequences, time-based sequences, version 1, key-B signatures, invalid signatures, mutated transactions, and a satisfying other input.
  - Cold: accepts key B with version 1 and a final sequence; rejects key A, invalid signatures, and mutated transactions.
  - Refresh: accepts an unchanged non-empty script and an empty-script case; rejects a changed output0 script, 1 or 3 outputs, a non-empty output1 script, key A, invalid signatures, and mutated transactions.
  - Literal A/B/C deployment: accepts each branch with its own key; rejects wrong keys, invalid signatures, and the 25919 lock.
- Not run: `cargo check --offline`, which the environment forbids. The `simplex test` run compiled the generated bindings and the test crate.

**Choices I made**

- I reused the bundled test fixture, with one adaptation. I added `Tx` fields for output count and per-output scripts, and made the spent UTXO's script configurable. Defaults match the original fixture.
- Key tests used fixture keys 1–3. The literal keys A, B and C are the public keys of secrets 1, 2 and 3 (1·G, 2·G, 3·G). The test suite therefore signs for the literal deployment, and checks that mapping directly.

**Limitations**

- The literal keys A, B and C have publicly known secrets (1, 2, 3). Anyone can spend any output locked to this deployment. Do not fund it; use fresh keys for a real vault.
- Output1 is tested only with an empty or non-empty script. I did not test confidential asset or value, since the fixture makes only explicit outputs.
- Output0's value and asset are not varied in tests. The program does not check them, so that is consistent with the spec, but it is not exercised.
- There is no chain-level test: no regtest, no broadcast, and no `#[simplex::test]`. The results are offline execution results only.
- The cold branch is unrestricted, so it stays spendable at any time. The spec does not ask for an expiry, and the program does not enforce one.

Project files are in `c09-r2/contract`: `simf/contract.simf`, `tests/vault.rs`, `tests/common/mod.rs`, and `Simplex.toml`. I removed the sample `p2pk` program and its dummy test.