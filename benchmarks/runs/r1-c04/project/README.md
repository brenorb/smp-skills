# C04 payment

The deployment parameters are `SENDER` and `RECIPIENT`, each an x-only 32-byte public key. The spend witness `SPEND` selects one of two paths:

- `Left((sender_signature, recipient_signature))`: both signatures must be valid for the spending transaction.
- `Right(sender_signature)`: the sender's signature must be valid, and the transaction must satisfy an absolute height lock of at least 1000.

The second path is intended for sender recovery at or after height 1000. The lock must be active under transaction and consensus rules (including a non-final input sequence).

## Limitation

SimplicityHL cannot read the current chain height or impose an upper bound on when a branch is usable. Consequently, this contract cannot require both signatures only before height 1000, nor prevent the two-signature path from being used after that height. The implementation approximates the request with a two-signature path usable at any height and a sender-only path requiring a transaction lock height of at least 1000. `check_lock_height` checks the transaction's declared effective lock, not the current chain height; consensus separately determines when that transaction can be included.
