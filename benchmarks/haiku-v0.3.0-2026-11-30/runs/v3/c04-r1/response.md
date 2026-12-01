The contract builds and all 29 offline execution tests pass (28 policy cases plus one key-literal check). I did not run regtest or consensus validation.

**Project:** `/private/tmp/claude-501/-Users-brenorb-code-PROJECTS-BLOCKSTREAM-smp-skills/63e87847-b175-4ea0-ab77-53f4a0cce17b/scratchpad/bench/runs/v3/c04-r1/contract`
- Program: `simf/contract.simf`. Build succeeds and `src/artifacts/metadata.json` lists it with CMR `8c32010e…e55777`.

**Interface**
- Fixed in source: sender A = `79be667e…1798` and recipient B = `c6047f94…9ee5`. The request fixes them, so they are literals, not parameters. There are no deployment parameters.
- Witness `SENDER_SIG: Signature`: always verified with A over `jet::sig_all_hash()`.
- Witness `RECIPIENT_SIG: Option<Signature>`:
  - `Some(sig)`: cooperation. B must also sign `sig_all_hash()`. No time restriction.
  - `None`: recovery. `jet::check_lock_height(1000)` requires the effective transaction lock height to be at least 1000.

**Validation** (`tests/contract.rs`, with the unmodified fixture in `tests/common/mod.rs`)
- Cooperation accepts with locktime 0, 999, 1000, a time-based locktime, and a final sequence. It rejects an invalid or third-party recipient signature, A's key as recipient, an invalid or third-party sender signature, B's key as sender, and swapped signatures. Its signature covers outputs, locktime, and inputs.
- Recovery accepts at locktime 1000 and above, below 500000000, and when another input is nonfinal. It rejects locktime 0 and 999, a final sequence with locktime 1000, time-based locktimes (≥500000000), an invalid or third-party sender signature, and B's key as sender. Its signature covers locktime and outputs. Unrequested outputs and extra inputs are not restricted.

**Repairs during testing:** Two failures came from my test code, not the contract. One test signed the base transaction but executed a variant with an extra input; the signature commits to inputs, so the fixed test expects rejection. The key-literal check had to match `common::pubkey`'s `0x`-prefixed hex strings. I also removed a recovery case that was rejecting for height reasons rather than the signature.

**Edits outside the generated scaffold:** I deleted the sample `simf/p2pk.simf` and `tests/p2pk_test.rs`. I added `hex = "0.4"` under `[dev-dependencies]` by editing `Cargo.toml`, not with `cargo add`.

**Limitations**
- Not run: regtest funding/spending and blockchain inclusion. The tests are offline execution tests in the fixture's transaction environment.
- The 1000 bound is a lower bound on the effective transaction lock height, not the chain tip. Recovery has no upper deadline, and cooperation stays available after 1000 as requested.
- Once the lock height reaches 1000, A can recover alone, which is what the request specifies.
- Outputs, amounts, assets and fees are not constrained. Ledger consensus and the other inputs' programs are separate.