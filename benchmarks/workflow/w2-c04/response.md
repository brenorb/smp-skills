Implemented C04 in the specified workspace.

The interface uses `SENDER` and `RECIPIENT` public key parameters. The `PATH` witness selects either two signatures, which authorize a cooperative spend, or a sender signature, which requires an effective transaction lock height of at least 1000. The implementation is in [contract.simf](/Users/brenorb/code/codex/2026-10-01/luna-simplex-w2-c04/c04/simf/contract.simf); [README.md](/Users/brenorb/code/codex/2026-10-01/luna-simplex-w2-c04/c04/README.md) describes the interface and limitation.

**Limitation:** Simplex cannot read current chain height or make the cooperative branch expire. Both signatures still authorize a spend at and after height 1000. The sender-only path enforces a transaction lock-height lower bound; actual block inclusion remains subject to consensus rules.

Validation succeeded: `simplex build` included the contract in generated metadata, `cargo check --offline` passed, and `simplex test --no-simplex --show-output` ran 7 acceptance and rejection tests, all passing. These tests execute the contract in the supplied offline fixture; they do not verify block inclusion on a live chain.
