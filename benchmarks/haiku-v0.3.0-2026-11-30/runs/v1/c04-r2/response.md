The contract is built and all 22 offline execution tests pass.

## Interface

Source: `contract/simf/contract.simf`

- **Deployment parameters:** `param::SENDER: Pubkey` (A) and `param::RECIPIENT: Pubkey` (B). These are fixed when the program is instantiated.
- **Witnesses:**
  - `witness::SENDER_SIG: Signature` is always verified with BIP340 over `jet::sig_all_hash()`.
  - `witness::RECIPIENT_SIG: Option<Signature>` selects the branch.
    - `Some(sig)`: cooperation. B's signature is verified over the same digest. There is no time restriction.
    - `None`: recovery. `jet::check_lock_height(1000)` must pass, so the effective transaction lock height must be at least 1000.
- **Transaction fields:** the digest and lock height come from the environment (`sig_all_hash`, `tx_lock_height` via `check_lock_height`). Nothing is taken from witnesses.

## Validation

- `simplex build` exited 0. `src/artifacts/metadata.json` and `contract.rs` cover `contract.simf`.
- `simplex test --no-simplex --show-output`: **22 tests run, 22 passed**. The tests are in `tests/contract.rs`, using the skill's execution fixture copied unchanged to `tests/common/mod.rs`. `hex = "0.4"` was added to `[dev-dependencies]`.
- The positive cases use the literal A and B. The fixture's signing keys are secrets 1 and 2, whose x-only keys are G.x = A and (2G).x = B. The acceptance tests confirm this.
- Coverage:
  - **Cooperation:** accepted at lock 0, 999, 1000, 1,000,000, a time-based lock, and a final sequence. Rejected for an invalid or wrong-key recipient or sender signature, a sender signature reused in the recipient slot, and a mutated output.
  - **Recovery:** accepted at lock 1000, 1001, 500,000, and when another input is nonfinal. Rejected at lock 0 and 999, with all inputs final at lock 2000, with a time-based lock, with an invalid or wrong-key sender signature, with the recipient key in the sender slot, and with a mutated output.
  - **Witness and roles:** a missing witness is rejected at satisfaction. Swapped roles reject the original signatures.
- Rejections assert the failure stage (`execution` or `satisfaction`), so a compile or argument error cannot pass as a rejection.

## Limitations

- Execution is offline in a fixture transaction environment. Nothing was broadcast or mined, and no regtest or chain inclusion was tested.
- `cargo check --offline` was not run, because the session allowed only the Simplex CLI. The test run compiled the generated bindings.
- Recovery needs only A's signature and lock ≥ 1000. It has no output, amount, or destination constraints, which the shared conventions forbid adding unless requested. Cooperation has no expiry, so the recovery and cooperation paths coexist indefinitely. Nothing stops B from cooperating after the timeout.
- The metadata CMR uses default arguments. The deployed CMR depends on the instantiated A and B.
- I removed the scaffold `p2pk.simf` and `p2pk_test.rs`. The project is at `contract/`.