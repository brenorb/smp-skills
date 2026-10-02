Implemented C05 in [contract.simf](/Users/brenorb/code/codex/2026-10-01/luna-simplex-w1-c05/c05/simf/contract.simf).

The spend witness `SPEND` selects one of two paths: `Left((sender_sig, recipient_sig, escrow_sig))` for agreement, or `Right(refund_sig)` for refund. Agreement verifies every supplied signature and accepts exactly two. Refund requires the sender’s signature and a block-based relative sequence of at least 1000 on the escrow input.

Validation passed: `simplex build` generated metadata and the contract binding, `cargo check --offline` succeeded, and all six tests passed under `simplex test --no-simplex --show-output`. The cases cover all signer pairs, too few or too many signatures, invalid signatures, and refund delay boundaries and sequence restrictions. Tests are in [contract.rs](/Users/brenorb/code/codex/2026-10-01/luna-simplex-w1-c05/c05/tests/contract.rs).

The contract can check transaction fields, but it cannot read current chain height or UTXO age. Consensus enforces the relative delay for inclusion; the offline fixture exercises the predicate, not actual block inclusion. The agreement path also remains usable after 1000 blocks, since the contract cannot impose an expiry on that branch.
