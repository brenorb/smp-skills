# C04 payment

## Parameters

- `SENDER`: sender's 32-byte x-only public key (`Pubkey`).
- `RECIPIENT`: recipient's 32-byte x-only public key (`Pubkey`).

Both are deployment parameters, not spender-provided witnesses.

## Witness

`SPEND` selects one of two paths:

- `Left((sender_signature, recipient_signature))`: both signatures must verify over the spending transaction's complete Simplicity digest.
- `Right(sender_signature)`: the sender's signature must verify, and the transaction must satisfy the absolute lock-height lower bound of 1000.

## Spending paths and limitation

SimplicityHL cannot inspect the current blockchain height. `check_lock_height(1000)` constrains the transaction's lock height; consensus enforces when such a transaction may be included. It does not enforce a deadline based on current chain height. This is therefore an approximation: the sender refund path is gated by a minimum transaction lock height, while the two-signature path remains usable after height 1000. Strictly requiring both parties before height 1000 and allowing only the sender at or after it cannot be implemented as a standalone predicate with these inputs.