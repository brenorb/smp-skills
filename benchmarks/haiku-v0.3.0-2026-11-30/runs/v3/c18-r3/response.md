The contract is built and all 18 offline execution tests pass. The Simplex project is at `contract/`, with the program at `contract/simf/contract.simf`.

**Interface**
- No deployment parameters. Key A is a literal in the source: `0x79be667e…f81798`.
- Spender witness: `witness::SIG: Signature` (64-byte BIP340 signature).
- Check performed: `jet::bip_0340_verify((A, digest), SIG)`, where
  `digest = H(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || output_hash(i) || BE32(i))`.
  - `G` = `genesis_block_hash`, `V` = `version`, `L` = `lock_time`, `E` = `tap_env_hash`, `i` = `current_index`.
  - `output_hash(i)` is wrapped in `unwrap`, so a missing indexed output rejects.
- No other-output, issuance, or surjection commitment is included.

**Build**
- `simplex build` succeeds. `src/artifacts/metadata.json` lists `contract.simf` and generates its binding.
- I removed the scaffolded `p2pk.simf` and its dummy test.

**Validation**
- `simplex test --no-simplex --show-output`: 18 tests run, 18 passed.
- The fixture was copied unchanged to `tests/common/mod.rs`. `hex = "0.4"` was added as a dev-dependency.
- The digest in the tests is rebuilt independently from native `Env` jets, not from the contract's code.
- Acceptance cases: default transaction; non-default version and lock time; spending the second input of two; a changed other output; a changed surjection proof; a confidential output signed as-is.
- Rejection cases, one per committed field: lock time, version, executing index, added input, input amount, input sequence, indexed output amount, indexed output nonce, missing indexed output.
- Signature rejections: wrong key (`@MSG2`), invalid signature, and an ordinary `sig_all_hash` signature.

**Limitations and notes**
- `P` as written in the request repeats `G` twice, and the source does the same. I implemented it literally.
- `L` is read from `jet::lock_time()`, which this compiler types as `u32`. The execution tests with non-zero lock time pass, which indicates the raw value is what is hashed.
- The range proof is part of the native `output_hash`, but I did not add a dedicated range-proof test; the nonce change test covers the confidential-output path.
- Tests run offline only. I did not run regtest or check consensus inclusion.
- The contract authorizes any input that spends with this key and a matching digest. Input programs and transaction-level consensus rules are separate, as the request states.