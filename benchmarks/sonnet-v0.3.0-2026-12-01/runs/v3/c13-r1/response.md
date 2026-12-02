I built the contract at `contract/simf/contract.simf`. `simplex build` succeeds and `contract.simf` appears in `metadata.json`. All 11 offline tests pass under `simplex test --no-simplex`. Regtest is unavailable, so nothing was run against a node.

## Interface
- **Fixed key:** `9bef8d55…c9964`, written as a literal in the program.
- **Parameters:** none.
- **Witness:** `SIG`, a 64-byte `Signature`.

## What the contract enforces
1. `T = H(BE32(version) || inputs_hash || output_hash(0) || output_scripts_hash || input_utxos_hash)`. A missing output 0 rejects through `unwrap`.
2. The signature is verified over `H(genesis_block_hash || T || tap_env_hash || BE32(current_index))`.
3. `t` comes from `tx_lock_time`, the effective absolute lock time. `elapsed = t - 1734967235` rejects on borrow. `ceiling = 1000 + elapsed` is computed in u64 and rejects on carry. Then `total_fee(asset 0) < ceiling` must hold.

## Tests
`tests/contract.rs` computes the digest independently from native jets, using the supplied fixture. It covers:
- **Fee boundary:** a fee just below the ceiling is accepted, and a fee equal to or above it is rejected, at `T0` and at `T0+500`. The maximum-`t` case is accepted just below the ceiling and rejected at it, so there is no overflow. Several zero-asset fee outputs are summed.
- **Lock time:** `t` below the base time is rejected, and so is a lock time of 500000000 (borrow). A height-type lock time is rejected. A final input sequence gives an effective lock time of zero, which is rejected.
- **Other assets:** a fee in another asset is not counted.
- **Output 0:** a transaction with no outputs is rejected.
- **Signatures:** an invalid signature, a signature from the wrong key and a plain `sig_all_hash` signature are all rejected.
- **What the signature covers:**
  - Changing the lock time, the fee amount, or other outputs' amounts and assets still passes.
  - Changing the amount or script of output 0, adding an output script, changing the version, adding an input, or changing the current index is rejected.

## Limitations
- No test key matches the fixed key. The positive-path tests run on a copy of the source with that literal replaced by test key 1. One test confirms the unmodified source rejects a test-key signature.
- Inclusion by a node and ledger validity were not tested. The contract checks only the stated predicate, so it does not stop the signer from paying a fee below the ceiling in a transaction that is invalid for other reasons.
- Confidential-output cases (the fixture's `edit` hook) were not exercised.