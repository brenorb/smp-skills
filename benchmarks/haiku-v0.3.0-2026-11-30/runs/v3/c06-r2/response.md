The contract is built and all 20 offline execution tests pass. One positive path is tested only through a substituted hash, because I don't have a preimage for the fixed target.

**Project:** `contract/` (created with `simplex init contract`). The spending program is `contract/simf/contract.simf`. `simplex build` succeeded, and `src/artifacts/metadata.json` lists `contract.simf`.

**Interface**
- No deployment parameters. Recipient A and sender B are fixed literals in the source.
- One spender witness, `BRANCH: Either<(u256, Signature), Signature>`:
  - `Left((preimage, recipient_sig))` is completion. It requires `SHA-256(preimage) == 66687aad…2925` and a BIP340 signature by A over `jet::sig_all_hash()`. It has no time check.
  - `Right(sender_sig)` is cancellation. It calls `jet::check_lock_height(1000)` and requires a BIP340 signature by B over `jet::sig_all_hash()`.

**Validation** (`simplex test --no-simplex --show-output`: 20 run, 20 passed)
- Completion accepts: matching preimage with recipient signature, final sequence with zero lock time, a large time-form lock time (no cutoff), and an extra unrelated input.
- Completion rejects: wrong preimage, sender signature, invalid signature, and a signature that doesn't cover a changed output.
- Cancellation accepts: lock height exactly 1000, 1001, and 499,999,999.
- Cancellation rejects: heights 0, 1 and 999; time-form lock times (500,000,000 and above); all-final sequences; recipient signature; invalid signature; and changed outputs.
- Cancellation accepts a lock contributed by another nonfinal input, since the effective lock is transaction-wide. It rejects a changed lock time, since nLockTime is signed.
- The test file also checks that the fixed keys are test keys 1 and 2, which are A and B.
- Every rejection checks that the program itself rejected (stage `execution`).

**Limitations**
- **Completion positive path with the real hash is not executed.** I don't have a preimage for `66687aad…2925`, and I can't derive one. The acceptance test instead replaces the target literal in a copy of the source with SHA-256 of a chosen preimage. A test also confirms the real source rejects that preimage.
- **No chain-level test.** Everything runs in the offline execution fixture. Nothing was broadcast on regtest, and node inclusion at the height boundary is not tested.
- **No output or destination checks**, as the request did not ask for them. Once height 1000 is reached, both branches stay spendable. Whoever gets a valid transaction first can complete or cancel, so the contract alone does not prevent races between recipient and sender.
- **Project edits made by hand:** I removed the scaffolded `simf/p2pk.simf` and `tests/p2pk_test.rs`. I added `hex = "0.4"` under `[dev-dependencies]` in `Cargo.toml` directly, since Cargo commands aren't allowed here. The fixture was copied unchanged to `tests/common/mod.rs`.
- `skill/` and `toolbox/` were not modified.