The escrow is built and all 17 offline execution tests pass. The project is at `contract/` inside the scratchpad run directory.

**Interface**

- Deployment parameters (fixed at instantiation): `SENDER` (A), `RECIPIENT` (B), `ESCROW` (C), each a `Pubkey`.
- Spend witness: `PATH: Either<(Option<Signature>, Option<Signature>, Option<Signature>), Signature>`.
  - `Left((sig_a, sig_b, sig_c))` is cooperation. Each present signature is verified against its own key, in A, B, C slot order. The valid count must be exactly 2. There is no time restriction.
  - `Right(sig)` is recovery. It requires a valid sender (A) signature and `jet::broken_do_not_use_check_lock_distance(1000)`, so the aggregate distance over all inputs must be at least 1000.
- C has no path of its own; its signature counts only inside cooperation.

**Validation**

- `simplex build` succeeded. `src/artifacts/metadata.json` contains `contract.simf` with a CMR. That CMR uses default arguments, so it is not the deployed commitment for A/B/C.
- `simplex test --no-simplex --show-output`: 17 run, 17 passed. Each acceptance or rejection case runs the real Simplicity execution through the fixture against a sighash-signed transaction. Rejections are required to fail at the `execution` stage.
  - Cooperation: all three pairs accept; all three valid, one signer only, none, escrow alone, invalid present signature (extra or in a counted slot), wrong slot, non-party key, and an altered transaction all reject. A cooperation spend with a final sequence and version 1 accepts.
  - Recovery: sequence 1000 and 1001 accept; 999 and 0 reject; the default disabled sequence rejects. Another input with 1000 satisfies the check, and one with 999, time-based or disabled flags do not. Version 1 rejects. B's, C's, and invalid signatures reject, as does an altered transaction.
- Bindings were compiled as part of the test build. I did not run `cargo check --offline` separately, since only the Simplex CLI was permitted.

**Choices I made**

- I used the literal A/B/C values as parameters. They match fixture secrets 1, 2 and 3, so the positive tests confirm the mapping.
- I used the aggregate jet because you asked for aggregate behavior. The skill's guidance says these jets are "broken_do_not_use", so keep this to the explicitly requested case.
- I removed the initializer's sample `p2pk.simf` and dummy test. `tests/common/mod.rs` is the unchanged fixture.

**Limitations**

- **The sample keys are public.** A, B and C are the public keys for secrets 1, 2 and 3, so anyone can sign for them. This instance is only test-grade and must not hold real funds. A real deployment needs the parties' own keys.
- There is no deadline. The cooperation branch stays usable forever, and recovery stays available as long as the sender is willing.
- The contract does not constrain outputs, amounts, assets or fees.
- The tests use a synthetic Elements environment, not a funded chain transaction. Nothing was broadcast or checked by node inclusion.
- The aggregate lock check accepts a 1000-block distance from any input, as the request specified. A separate input can therefore unlock recovery for this input.