The vault compiles and all 28 offline execution tests pass.

**Interface** (`contract/simf/contract.simf`)
- Single witness `witness::SPEND: Either<Signature, Signature>`.
- `Left(sig)` is the hot path. It needs a BIP340 signature by key A (`0x79be667e…1798`) over `jet::sig_all_hash()`, and aggregate relative distance ≥ 1000.
- `Right(sig)` is the cold path. It needs a BIP340 signature by key B (`0xc6047f94…9ee5`) over `jet::sig_all_hash()`, with no time check.
- Keys are literals because the request assigns them. There are no deployment parameters, and no output, amount, or asset checks.
- The aggregate distance comes from `jet::broken_do_not_use_tx_lock_distance()`. I used it because the request explicitly asks for the aggregate C05 behaviour. The jet name is a warning, not a rejection; the tests confirm the behaviour matches C05.

**Validation**
- `simplex init contract` created the project. I removed the sample `p2pk` source and dummy test, and set `[build]` in `Simplex.toml`.
- `simplex build` succeeded. `src/artifacts/metadata.json` lists `contract.simf` with CMR `84822d406e3760393b3a2b91211a0a5aa2754d049fb4bd1d82e927719f532894`.
- `tests/common/mod.rs` is the unchanged bundled fixture. `hex = "0.4"` was added to dev-dependencies.
- `simplex test --no-simplex --show-output --no-fail-fast`: 28 run, 28 passed.
  - Hot acceptance covers the threshold (1000) and above, a qualifying second input, the maximum over inputs, and high bits above 16 being ignored.
  - Hot rejection covers 999 and 0, version 1, bit 31 disabled, bit 22 time-based, disabled or time-based other inputs, a cold-key or third-key or invalid signature, and signature coverage of outputs and inputs.
  - Cold acceptance covers the default transaction, zero or sub-1000 distance, version 1, disabled sequence, and locktime with final sequence.
  - Cold rejection covers the hot key, third key, invalid signature, and signature coverage of outputs and inputs.
  - Branch crossing is rejected in both directions.
- The one failure in the first run was my own test: I assumed the fixture default sequence `0xfffffffe` had a lock. It has bit 31 set, so it carries no lock and the contract correctly rejected it. I changed that case to a rejection test and reran.

**Limitations**
- Only offline execution was tested. No regtest funding or broadcast was run.
- Execution tests do not prove that a node includes the transaction at any particular height.
- The contract has no upper deadline. The hot branch stays spendable indefinitely, and any input can satisfy the aggregate distance, as the request specifies.
- The cold path has no time restriction, so whoever holds key B can spend at any time. The contract imposes no output, destination, or fee policy, as requested.