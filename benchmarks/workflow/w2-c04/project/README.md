# C04 payment contract

The deployment parameters are `SENDER` and `RECIPIENT`, both x-only public keys. The `PATH` spend witness selects one of two branches:

- `Left((sender_signature, recipient_signature))` verifies both BIP340 signatures over the complete spending transaction digest.
- `Right(sender_signature)` verifies the sender's signature and requires the transaction's effective absolute lock height to be at least 1000.

The cooperative branch is usable immediately and remains usable after height 1000. Simplex predicates can enforce a transaction's minimum lock height, but cannot inspect current chain height or impose an upper bound on when a branch is valid. Therefore the requested strict rule (“both signatures only before 1000”) cannot be enforced by this standalone contract. The sender-only branch is the closest consensus-enforceable refund path; actual inclusion is still subject to blockchain locktime rules.
