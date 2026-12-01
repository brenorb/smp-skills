The contract is built and all 30 offline execution tests pass. The project is at `contract/` inside the workspace.

**Interface**

- Source: `contract/simf/contract.simf`. It has no parameters.
- Witness: `SIG: Signature`, a 64-byte BIP340 signature.
- Fixed key: `9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964`, written as a literal in the source.
- Build: `simplex build` succeeds. `src/artifacts/metadata.json` lists `contract.simf` with CMR `8bde06d7e3a84805328d8bf5b6a600f7449140955dd0d0a9b5e098c2bf63b12a`. That CMR is for the source as written, with no deployment parameters.

**Acceptance rules as implemented**

1. `output_hash(0)` must exist. `unwrap` rejects if it does not.
2. `T = H(BE32(version) || inputs_hash || output_hash(0) || output_scripts_hash || input_utxos_hash)`.
3. `digest = H(genesis_block_hash || T || tap_env_hash || BE32(current_index))`. The signature is verified over this digest with `bip_0340_verify`.
4. `t = tx_lock_time()`. `elapsed = t - 1734967235` with `subtract_32`, rejecting on borrow. `ceiling = 1000 + elapsed` with `add_64`, rejecting on overflow.
5. `total_fee(0x00…00) < ceiling`, with `lt_64`. Fees in other assets are excluded.

**Validation** (`contract/tests/contract.rs`, using the copied fixture)

- Acceptance: fee boundaries at elapsed 0, 500 and `u32::MAX`; other-asset fees ignored; zero-asset fee outputs summed; a nonfinal input in any position enables the lock time; other outputs' amounts, assets and confidential data may change.
- Rejection: fee equal to the ceiling at each boundary; `t` one below the base time; lock time 0 or a height lock; all inputs final; signatures from another key, `@SIG1` and `@INVALID`; missing output 0.
- Signature coverage: changing output 0's amount or script, any output script, an input's amount or sequence, version, genesis, the executing index or the internal key each rejects.
- The expected digest is computed in the tests from native jets, independently of the contract.
- Every `rejects()` asserts the failure came from execution.

**Limitations**

- The fixed key has no secret available here, so the positive paths sign with test key 1. They replace the fixed key literal in a copy of the source with test key 1's key. The real source is only tested for rejection of a test-key signature.
- Transactions with no absolute time lock, or with `t < 1734967235`, are rejected. This follows from the rule that `elapsed` must not borrow. The spec does not say how such spends should be handled, so I implemented it literally.
- No regtest or consensus validation was run. All results are from the offline transaction-environment fixture.
- Setup deviations: I trimmed `Simplex.toml` to the skill's minimal config. I deleted the initializer's `p2pk.simf` and its dummy test. I added `hex = "0.4"` to `[dev-dependencies]` by editing `Cargo.toml` directly, because `cargo add` is not available.