I built the contract in `contract/simf/contract.simf`. It compiles with `simplex build`, and all 11 tests pass with `simplex test --no-simplex --show-output`. The first test run had one failure, caused by a mistake in my test setup (the input amount was too small for the large fee being tested), not by the contract. I fixed the test and everything then passed.

## Interface
- **Witness:** `SIGNATURE: Signature` (64-byte BIP340 signature).
- **Parameters:** none. The key `9bef8d55…9964`, start time `1734967235`, base ceiling `1000` and fee asset `0x00…00` are written into the program as fixed literals.
- **Rules:**
  1. **Output0 must exist.**
  2. **Signature:** it must verify under the fixed key over the custom message `M = H(G || T || E || BE32(i))`, where `T = H(BE32(V) || inputs_hash || output_hash(0) || output_scripts_hash || input_utxos_hash)`. All values come from the native jets (`genesis_block_hash`, `tap_env_hash`, `current_index`, `version`, and so on), and genesis appears once.
  3. **Fee ceiling:** `t` is the effective absolute lock time (`jet::tx_lock_time()`).
     - `elapsed = t - 1734967235` uses the standard library's `sub_32`, which rejects on borrow.
     - `ceiling = 1000 + elapsed` uses `add_64` after widening to 64 bits, which rejects on overflow.
     - The spend is accepted only if `total_fee(0x00…00) < ceiling`.
- Nothing else is checked: no output count, no amount or asset rules, and no issuance or surjection commitments.

## What the tests checked
The tests swap the fixed key for test key 1 in a copy of the source, because the fixed key's secret is unknown. They compute the expected message separately from native jets in Rust, not with the contract's own code.

- **Fee boundaries:**
  - At `t = T0`: a fee of 999 is accepted and 1000 is rejected.
  - At `T0+1`: 1000 is accepted and 1001 is rejected.
  - At `T0+500`: 1499 is accepted and 1500 is rejected.
  - At `t = 0xFFFFFFFF`: ceiling−1 is accepted and ceiling is rejected (no overflow).
- **Lock time:**
  - These are rejected: `T0−1` (borrow), 0, a height-type lock time, and 500000000.
  - If every input sequence is final the effective lock time is zero, so the spend is rejected. Adding one nonfinal input makes it accepted again.
- **Fee totals:** several fee outputs in asset 0 are added together. A very large fee in another asset is ignored.
- **Signature:** these are rejected: a wrong key, an all-zero signature, a signature over `sig_all_hash` instead of the custom message, and the unmodified contract (fixed key) with a test-key signature.
- **Missing output0:** rejected.
- **What the signature covers:** I signed one transaction and ran a changed one.
  - **Rejected** when any of these change: version, input sequence, txid, input amount, input script, annex, output0's amount, asset or script, another output's script, an added output, an added input, genesis, internal key (via `E`), or the current index.
  - **Accepted** when these change: lock time, or a non-zero output's amount or asset. A changed lock time is still subject to the fee ceiling.

## Limitations
- The tests use test key 1 in place of the fixed key. With the real key, I only checked that test signatures fail.
- I did not run fuzz tests or regtest.
- Two tests change values without rebalancing the transaction, so the transaction-level balance check isn't modelled. This contract only decides whether this input may be spent; the rest of the transaction must still be valid under ledger consensus.
- Because the signature leaves out lock time, the spender can pick any lock time and so raise the ceiling. Since the lock time is only a lower bound, the ceiling effectively depends on how long the spender waits. This is how the request specified it.