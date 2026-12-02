I built the contract and it works: `simplex build` succeeds, and all 12 tests pass with `simplex test --no-simplex --show-output` (12 run, 12 passed). The only fix needed was a miscounted byte-length check in my test helper (6 hashes, not 7). After the final run I edited one test comment, which changes no code.

## Interface
- **Program:** `contract/simf/contract.simf`. It has no parameters, and key A (`79be667e…f81798`) is written into the code as a fixed value.
- **Witness:** `SIGNATURE: Signature`, a 64-byte BIP340 signature.
- **Policy:**
  1. It reads `i = current_index` and requires output `i` to exist (`unwrap(jet::output_hash(i))`).
  2. It hashes `G || G || BE32(version) || BE32(raw lock_time) || tap_env_hash || inputs_hash || input_utxos_hash || output_hash(i) || BE32(i)` with SHA-256.
  3. It checks the signature with `jet::bip_0340_verify((A, digest), SIGNATURE)`.

  Every value comes from the transaction itself. There is nothing else: no `sig_all_hash`, no other outputs, no issuance or surjection-proof commitments, no time limits and no amount checks.

## Tests (`contract/tests/contract_test.rs`)
The tests build the expected digest separately in Rust from the native jet values. They also check its length (204 bytes) and that A is test key 1.

- **Accepted:**
  - the default transaction, including with version 1, a time-based lock time, a non-zero genesis or an annex
  - spending from input index 1
  - index 2 once a third output exists
- **Rejected for a bad signature:**
  - the wrong key (`@MSG2`)
  - a signature of all zeros
  - key A's signature over `sig_all_hash`
  - key A's signature over a similar digest that uses `outputs_hash` instead of `output_hash(i)`
- **Rejected when output `i` is missing:** index 2 with only 2 outputs.
- **Rejected when a covered field changes after signing:**
  - output `i`'s amount, script, asset or nonce
  - version
  - raw lock time, including when every sequence is final
  - genesis
  - internal key (which changes `tap_env_hash`)
  - another input's sequence, vout or annex, or an added input
  - another spent output's amount, script or asset
  - the current index, even when the outputs at both indexes are identical
- **Accepted when an uncovered field changes:**
  - other outputs' amount, script or nonce, or an added output
  - issuance added to either input

## Limitations
- **Range proofs and surjection proofs:** no test changes output `i`'s range proof. The test fixture has no easy way to build one, so I removed my unfinished attempt rather than leave a test that checks nothing. The range proof is still covered because the contract uses the native `output_hash(i)`. There is also no test showing that surjection-proof changes are allowed.
- **No regtest or fuzz runs:** I didn't run regtest (it's unavailable) or the fuzz tests. Passing this check doesn't make a transaction valid on the ledger.
- **Unpinned standard library:** `Simplex.toml` doesn't pin a version tag for the standard library. The contract doesn't import anything from it, though.
- **Intended open fields:** as you specified, other outputs and issuances aren't covered, so they can be changed after signing.