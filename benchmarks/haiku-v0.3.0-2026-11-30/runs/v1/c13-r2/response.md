The contract compiles and the offline tests pass (10/10), but the acceptance path is not exercised: no test produces a valid signature, so no case shows a spend being accepted.

**Interface** (`contract/simf/contract.simf`)
- No deployment parameters. The key `9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964` is a literal in the source.
- One spender witness: `witness::SIG: Signature` (64 bytes).
- Checks, in order:
  1. `output_hash(0)` must exist (`unwrap`).
  2. `T = H(BE32(V) || inputs_hash || output_hash(0) || output_scripts_hash || input_utxos_hash)`.
  3. `bip_0340_verify` over `H(G || T || E || BE32(i))`, using `genesis_block_hash`, `tap_env_hash` and `current_index`.
  4. `t = tx_lock_time()`; `elapsed = t - 1734967235` with borrow rejected; `ceiling = 1000 + elapsed` in u64 with overflow rejected.
  5. `total_fee(asset 0) < ceiling` (strict).
- Nothing else is added: no output count, no decreasing-change rule, no issuance or surjection commitment.

**Validation**
- `simplex build` succeeds, and `metadata.json` lists only `contract.simf`.
- `simplex test --no-simplex --show-output`: 10 of 10 passed.
  - `tests/contract.rs` (4 rejection tests plus a compile/satisfy check): invalid signature, malformed signature encoding, a fixture-key signature over the native digest, and a missing output0. The output0 case also has an invalid signature, so it does not isolate the output check.
  - `tests/fee_ceiling.rs` (6 tests): ceiling boundaries (999 passes, 1000 fails), elapsed growth, borrow below base, no effective time lock (height lock, final sequence, zero), and the large-elapsed boundary around 2^31.
- The fee tests run on `tests/fee_only.simf`, a test-only copy of the fee tail with the output, digest and signature steps removed. They do not test the deliverable.

**Bug found and fixed**
- `jet::left_extend_32_64` sign-extends. With elapsed ≥ 2^31 every fee was accepted. Replaced with `jet::left_pad_low_32_64`, which zero-extends (verified by a probe).

**Limitations**
- No valid-signature case exists. The digest needs native `tap_env_hash`, `inputs_hash`, and related values, which the offline harness cannot read: `main` must return unit, and the raw simplicity-lang node API was not usable within the session. The positive path, including the fee check on a valid spend, is therefore unexecuted.
- The fee tests depend on my reading of `total_fee`: I used an empty-script, asset-0 output as the fee. I did not verify this against Elements consensus. Other-asset fees being excluded is not tested.
- I changed the harness: `tests/common/mod.rs` is the fixture plus `no_output0` and `fee` fields and an asset-0 fee output. The fixture was otherwise not edited to pass tests.
- Other changes: added `hex` to `[dev-dependencies]`; simplex re-resolved the lock file; removed the scaffold `p2pk.simf` and `p2pk_test.rs`.
- `cargo check --offline` was not run, since direct Cargo commands are excluded. The `simplex test` runs did compile the generated bindings.