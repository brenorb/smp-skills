The contract is built and all 18 offline execution tests pass. The project is at `contract/` in the workspace.

**Interface** (`simf/contract.simf`, metadata entry `contract.simf`, CMR `5e13ac3f…9891a5`)
- Fixed literals, no parameters: sender A = `79be667e…1798`, recipient B = `c6047f94…09ee5`.
- Witness `SENDER_SIG: Signature`: BIP340 signature by A over `jet::sig_all_hash()`. Always required.
- Witness `RECIPIENT_SIG: Option<Signature>`:
  - `Some(sig)`: cooperation. B's signature must also verify over the same digest. No time restriction.
  - `None`: recovery. `jet::check_lock_height(1000)` must pass, so the effective transaction lock height must be at least 1000.

**Validation**
- `simplex init contract`, then `simplex build` exited 0 and `metadata.json` lists `contract.simf`.
- `simplex test --no-simplex --show-output`: 18 run, 18 passed.
- Acceptance: cooperation with final, zero, 999, 1000, 1001 and 500000000 locktimes. Recovery at exactly 1000 and above it. Both branches with an unrequested output change, correctly signed.
- Rejection: recovery at 999, 1 and 0; recovery with a final sequence and locktime 1000; a time-based locktime of 500000000; invalid or wrong-key sender signatures; invalid, sender-key and wrong-tx recipient signatures; a signature made over a different transaction in both branches.

**Limitations and choices**
- Execution tests only. I did not run regtest or check consensus inclusion, so the 1000 bound is verified only as the transaction field the program reads.
- The lock is a lower bound. Recovery stays spendable at any later height, and cooperation has no expiry either. The contract cannot express a deadline.
- The `hex` dev-dependency is added to `Cargo.toml` for the fixture; it compiled offline.
- I removed the initializer's sample `p2pk.simf` and `p2pk_test.rs`. `Simplex.toml` now sets `src_dir = "./simf"`, per the reference.
- `skill/` and `toolbox/` were not modified.