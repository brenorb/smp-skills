I built the contract in `contract/`. `simplex build` succeeds, and all 17 tests pass under `simplex test --no-simplex`.

**Interface**
- The entry point is `contract/simf/contract.simf`. It has one witness, `SIGNATURE`, a 64-byte Schnorr signature. The key is fixed in the source as `9bef8d55…9964`. There are no parameters.
- `contract.simf` requires `output_hash(0)` to exist.
- It then verifies the signature over `H(G || T || E || BE32(i))`. Here `T = H(BE32(V) || inputs_hash || output_hash(0) || output_scripts_hash || input_utxos_hash)`, built in `simf/lib/digest.simf`.
- Finally it passes `tx_lock_time()` to `check_fee` in `simf/lib/fee.simf`. That computes `elapsed = t - 1734967235` as u32 and rejects on borrow. It then computes `ceiling = 1000 + elapsed` as u64 and rejects on overflow. It requires `total_fee` for the zero asset to be strictly below `ceiling`.

**Tests executed**
- **Fee boundary:** fee 1000 at lock time 1734967235 is rejected, and 999 is accepted. At lock time 1734967236, fee 1000 is accepted and 1001 is rejected.
- **Lock time:**
  - A lock time before the start is rejected. That includes 0 and a height-style value.
  - All-final sequences make the effective lock time zero, so the spend is rejected.
  - A non-final sequence on another input makes the lock time effective, so the spend is accepted.
- **Fees:** fees in other assets are ignored, and multiple zero-asset fee outputs are summed.
- **Output 0:** a transaction with no output 0 is rejected.
- **Signature:**
  - The signature is checked against the independently computed digest, built from native jets in the test.
  - A `sig_all_hash` signature, a wrong key and an invalid signature are rejected.
  - Changing output 0, an output script, the version, the inputs or a spent UTXO amount is rejected.
  - Changing the lock time, or other outputs' amounts or assets with scripts unchanged, is accepted.
- **Helpers:** the `fee_ceiling` boundaries up to `u32::MAX` are tested directly, along with `lbtc_fee`, `check_fee` and the digest helpers.

**Limitations**
- The tests substitute test key 1 for the fixed key, because its secret isn't available. The `source_has_fixed_key` test checks that the literal is in the source. The real key's signatures were not exercised.
- I did not run `--fuzz` or regtest.
- `tx_lock_time()` is assumed to be the effective lock time. The final-sequence and non-final-sequence tests behave that way.
- `output_hash(0)` is implicitly confidential-proof-aware, as the native jet defines it. I did not test confidential outputs.
- `digest_helpers_run` only checks that the digest helpers execute. The digest's contents are covered by the signature tests against the independent digest.