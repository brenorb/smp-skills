The contract is built and all 27 offline execution tests pass.

**Project:** `contract/` (created with `simplex init contract`), source at `contract/simf/contract.simf`.

**Interface**
- Fixed in the source: sender `A` = `0x79be667e…1798` and recipient `B` = `0xc6047f94…09ee5`. Neither is a parameter, so the program has no deployment arguments.
- Witness `SENDER_SIG: Signature` is always required.
- Witness `RECIPIENT_SIG: Option<Signature>`:
  - `Some(sig)` selects cooperation. Both signatures must verify, with no time restriction.
  - `None` selects recovery. The sender signature must verify and `jet::check_lock_height(1000)` must pass, so the effective transaction lock height must be at least 1000.
- Every signature is a BIP340 check over `jet::sig_all_hash()`.

**Validation**
- `simplex build` exits 0 and `src/artifacts/metadata.json` lists `contract.simf` with its CMR. The generated `ContractProgram` binding has the witnesses above.
- `simplex test --no-simplex --show-output` ran 27 tests, all passing. `rejects()` in the fixture only passes when the program itself fails in execution.
- Acceptance cases cover:
  - cooperation with no lock, below 1000, at and above 1000, and time-based locktimes;
  - cooperation with changed version, outputs and extra inputs;
  - recovery at 1000 and above;
  - recovery when a sibling input is nonfinal.
- Rejection cases cover:
  - recovery at 999, at locktime 0, with all-final sequences, and with time-based locktimes;
  - an invalid or wrong-key sender signature in recovery;
  - an invalid, wrong-key or swapped recipient or sender signature in cooperation;
  - changed outputs or locktime when the signature is over a different transaction.
- Missing `SENDER_SIG` or missing `RECIPIENT_SIG` fails at the satisfaction stage.
- A test confirms the fixed literals equal the fixture's test keys 1 and 2.

**Changes to the scaffolding**
- `Simplex.toml` `[build]` section enabled as in the reference.
- `hex = "0.4"` added as a dev-dependency.
- `tests/common/mod.rs` is the unchanged fixture copy.
- Removed the initializer's `p2pk` sample, its artifact, and the dummy test.

**Limitations**
- No regtest or on-chain test was run. Execution tests check the program's view of the transaction, not inclusion by a node.
- Timelocks are lower bounds only. Recovery has no expiry, and cooperation stays available after 1000 by design. The contract cannot read the current chain height.
- The lock check uses the effective transaction lock height; it does not check the current input's sequence, so a sibling nonfinal input can satisfy it, as the conventions specify.
- Two cases used to show the intended behaviour are not independently checked against consensus rules. Those are the nonfinal sibling input and locktimes at 500000000 or above.