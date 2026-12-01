The contract is built and all 18 offline execution tests pass. It is at `contract/` inside the scratchpad run directory.

**Interface**
- Program: `simf/contract.simf`, entry `main`, no deployment parameters.
- Witness: `SIG: Signature`, a 64-byte BIP340 signature by fixed key A (`79be667e…1798`).
- Verified message: `H(G || G || BE32(V) || BE32(L) || E || BE32(current_sequence) || annex_encoding || input_utxo_hash(i) || outputs_hash || issuances_hash || output_surjection_proofs_hash)`.
- `G` is `genesis_block_hash`, `E` is `tap_env_hash`, `L` is `lock_time()`, and `annex_encoding` comes from `jet::annex_hash`, which emits `00` or `01 || hash`.
- The current outpoint and index bytes are not included. `input_utxo_hash` uses the executing index.

**Validation**
- `simplex build` succeeded. `metadata.json` lists `contract.simf` with CMR `93c95541…16be9`.
- `simplex test --no-simplex --show-output` gave 18 passed, 0 failed.
- Acceptance cases: the key-A signature over the specified digest; a changed current outpoint; changed other-input outpoint, sequence and annex; a nonzero raw lock time.
- Rejection cases: wrong key; invalid signature; signature over a different message; native `sig_all_hash` signature.
- Each committed field has a rejection test with the signature fixed to the base transaction: version, raw lock time, current sequence, current annex, current input UTXO amount, outputs, added input (issuances), genesis, internal key (tap env), and output surjection proofs.
- The test digest is recomputed from native environment jets in `tests/contract.rs`, not from contract code.

**Choices I made**
- I kept `G || G` as written, so the genesis hash appears twice.
- I read "lock_time" as the raw transaction field. The compiler accepted `lock_time()` as `u32`.
- The outpoint test changes the executing input's txid and vout, and expects acceptance.

**Limitations**
- No test executes with a current index other than 0, so `input_utxo_hash(i)` for i > 0 is untested. The test digest helper does handle any index.
- No test attaches real issuance data to an input. Issuance changes are only covered by adding an input.
- I did not run on regtest or check node consensus. These are execution-level results in the Simplex transaction environment.
- The test digest is my own reading of the specification, so a misreading would appear in both the contract and the tests.