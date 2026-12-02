I built the contract in `contract/`. It compiles with `simplex build`, and all 11 tests pass under `simplex test --no-simplex --show-output`.

## Interface
- **Witness:** `SIGNATURE: Signature` (64-byte BIP340).
- **Parameters:** none. The key `0x9bef8d55…06c9964` is a literal in the contract.
- **Files:**
  - `simf/contract.simf`: `main` only. It checks the signature against `signed_message()`, then runs `check_fee_ceiling()`.
  - `simf/lib/digest.simf`:
    - `T = H(BE32(version) || inputs_hash || unwrap(output_hash(0)) || output_scripts_hash || input_utxos_hash)`
    - `M = H(genesis_block_hash || T || tap_env_hash || BE32(current_index))`
    - The spend is rejected if output 0 doesn't exist. The genesis hash is included once.
  - `simf/lib/fee.simf`:
    - `t = jet::tx_lock_time()`, the effective absolute lock time.
    - `elapsed = sub_32(t, 1734967235)` rejects on borrow.
    - `ceiling = add_64(1000, u32_to_u64(elapsed))` rejects on overflow.
    - Requires `total_fee(0x00…00) < ceiling`.
  - All arithmetic comes from the standard library; there are no custom math helpers.

## Tests (`tests/contract_test.rs`)
The tests compute the expected message separately, from native environment values in the fixture, not from the contract's code. Since nobody here holds the fixed key's secret, the tests sign with a copy of the source where only that key is swapped for test key 1. A separate test confirms that the real source rejects a signature from test key 1.

- **Fee ceiling, at the exact edges:**
  - At `t = 1734967235` the ceiling is 1000: a fee of 999 is accepted, 1000 is rejected.
  - At `t + 500`: 1499 is accepted, 1500 is rejected.
  - At `t = u32::MAX`: ceiling − 1 is accepted, the ceiling itself is rejected.
  - Several fee outputs in asset 0 are added together.
  - Fees in other assets are ignored.
- **Lock time:**
  - Rejected for `t = epoch − 1`, for a lock time given as a block height, and for 0.
  - Rejected when every input's sequence is final, because the effective lock time is then 0.
  - Accepted when at least one input is nonfinal.
- **Signature:** rejected for the wrong key, a signature over `sig_all_hash` instead of the custom message, all-zero bytes, and the real fixed key (as above). Also rejected when output 0 is missing.
- **Fields the signature covers:** I signed one transaction and ran a changed one. The spend is rejected after changing any of these:
  - output 0's amount, asset or script
  - another output's script, or adding an output
  - the version
  - an input's sequence or vout, or adding an input
  - a spent output's amount or script
  - the genesis hash
  - the internal key (via `tap_env_hash`)
  - the current input index
- **Fields it doesn't cover:** the spend is still accepted after changing the lock time, output 1's amount, or output 1's asset.

## Limitations and notes
- `elapsed` fits in 32 bits, so the 64-bit addition can never overflow. The overflow check is there as requested, but no test can trigger it.
- The contract doesn't check whether the transaction balances under ledger rules. That is consensus's job, and the test fixture doesn't enforce it either.
- As requested, there are no checks on output count, issuance, surjection proofs or how change may vary. Other outputs' amounts, assets, nonces and proofs can change without breaking the signature.
- Only `--no-simplex` unit tests were run. I didn't run fuzz tests, and regtest isn't available here.
- The standard library is installed without a pinned `tag`. Its code becomes part of the contract's address, so pin a release before deploying.