Implemented the Simplex project in [c05_escrow](/Users/brenorb/code/codex/2026-10-01/luna-simplex-w2-c05/c05_escrow).

- **Interface:** deployment parameters `SENDER`, `RECIPIENT`, and `ESCROW`; spend witness `SPEND` selects either three optional signatures for agreement or a sender refund signature.
- **Validation:** agreement requires exactly two present signatures, and every present signature must be valid. The refund branch verifies the sender and requires a block-based relative sequence delay of at least 1,000.
- **Checks:** `simplex build` succeeded and generated metadata for `contract.simf`; `cargo check --offline` succeeded; all 5 offline acceptance/rejection tests passed, covering signature subsets, invalid signatures, escrow-only attempts, and refund delay cases.

**Consensus limitation:** Simplex cannot read current chain height or UTXO age. Consensus uses the transaction sequence and input age to enforce the relative delay, so the offline tests validate the contract’s transaction checks, not block inclusion. The agreement branch also remains usable after 1,000 blocks; a standalone contract cannot make it expire.
