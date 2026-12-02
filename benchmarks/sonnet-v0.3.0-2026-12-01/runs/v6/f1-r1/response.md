I wrote 14 fuzz tests in `contract/tests/contract_fuzz.rs`, and all 14 pass on this contract. The run was `simplex test --fuzz --show-output --no-fail-fast`.

**Setup:** I ran `simplex init contract` and removed the sample contract and its test. The contract is saved unchanged as `contract/simf/contract.simf`, and `simplex build` succeeds. I skipped the `Simplex.toml` and `simplex install` steps from the skill's workflow, since the contract uses only jets.

**What the tests cover:**
- **Left (sender, timeout):**
  - With `TIMEOUT = 1000`, a spend with lock height 1000 or 1000+5000 is accepted.
  - A spend with lock height 999, a zero lock, a final sequence (`0xffffffff`), or a lock that is a timestamp (600,000,000) is rejected.
  - A random-case test compares the contract's verdict with a rule computed from the transaction's effective lock height. It also shuffles inputs and outputs.
  - Left ignores `HASH`.
  - `TIMEOUT = 0` accepts a zero lock.
  - Only the sender's key signs. The recipient key is a random one.
- **Right (recipient, preimage):**
  - The correct preimage is accepted at lock 0 and with a final sequence, and also at 999, 1001 and a timestamp lock.
  - A random-case test checks the verdict against SHA-256 of the witness preimage.
  - A `HASH` that differs from the correct hash in its first byte, in its last byte, or that equals the raw preimage is rejected.
  - Only the recipient's key signs. The sender key is a random one.
- **Signatures:** the fuzz engine's built-in checks ran on accepted cases. These re-run each case with a wrong key and a replayed signature, and expect rejection. Output redirection was only checked on the Left cases, because the Right-branch scenarios do not mark an output as locked.

**Not done:**
- **No mutation testing:** I did not change the contract on purpose to confirm the tests catch it, so the claim that they fail on a wrong contract is untested.
- **No random wrong preimages:** `requires_witness` pinned the signature placeholder and caused a false "unsound" failure. I switched to a fixed correct preimage with `bind_witness` and covered wrong-hash cases with the fixed `HASH` tests.
- **Stale file:** `fuzz-failures/` holds the file saved by that failed run. It passes on replay now and can be deleted.