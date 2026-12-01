The contract is built, and all 22 offline execution tests pass.

**Project:** `contract/` (created with `simplex init contract`). The spending program is `contract/simf/contract.simf`. I removed the scaffold `p2pk.simf` and its dummy test, and kept the default `Simplex.toml`.

**Contract logic**
```
let digest = jet::sig_all_hash();
jet::bip_0340_verify((SENDER, digest), SENDER_SIG);          // always
match RECIPIENT_SIG {
    Some(sig) => jet::bip_0340_verify((RECIPIENT, digest), sig),  // cooperation, no time limit
    None      => jet::check_lock_height(1000),                    // recovery
}
```

**Interface**
- Deployment parameters: `SENDER: Pubkey` (A), `RECIPIENT: Pubkey` (B). The tests instantiate them with the literals.
- Witnesses: `SENDER_SIG: Signature` (required); `RECIPIENT_SIG: Option<Signature>` (`Some(sig)` selects cooperation, `None` selects recovery).
- Build: `simplex build` succeeded, and `metadata.json` lists `contract.simf`. The metadata CMR uses default arguments, so it is not the deployed CMR.

**Validation**
- `simplex test --no-simplex --show-output`: 22 tests run, 22 passed, exit 0.
- The tests use the reusable fixture from the skill, copied unchanged to `tests/common/mod.rs`. It executes the real program against an Elements transaction environment with real BIP340 signatures over `sig_all_hash`. The tests are in `tests/contract.rs`.
- Fixture keys 1 and 2 are A and B. The acceptance tests confirm this, since a signature only verifies under its own key.
- Coverage:
  - Cooperation accepts with both valid signatures at any locktime, including zero, below 1000, and timestamp-range values.
  - Cooperation rejects an invalid recipient signature, a recipient signature from another key, a sender signature from the recipient key, an invalid sender signature, and an altered transaction.
  - Recovery accepts at effective height 1000 and above, including 499,999,999.
  - Recovery rejects 999, 0, a final sequence (effective height 0), timestamp-range locktimes, an invalid sender signature, the recipient key alone, and an altered transaction.
  - A missing sender witness or a missing recipient witness is rejected at the satisfaction stage.

**Limitations**
- Deadlines are not enforced: cooperation stays available after any time, as the request specifies. Recovery is a lower bound on the transaction's effective height, not a check against the chain tip.
- An omitted `RECIPIENT_SIG` witness is a satisfaction error, not a recovery path. Recovery requires the witness to be present with the value `None`.
- Not tested: on-chain or regtest inclusion, multi-input interactions where another input's sequence affects the lock, and output or asset constraints (none were requested).
- I did not run `cargo check --offline` directly, because the environment restricts direct Cargo use. `simplex test` compiled the generated bindings and the tests.