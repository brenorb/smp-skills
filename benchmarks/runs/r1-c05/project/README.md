# Three-party escrow

Deployment parameters are `SENDER`, `RECIPIENT`, and `ESCROW`, each a 32-byte x-only public key. The spender supplies one `SPEND` witness, which selects either an agreement pair or the sender refund path. Each signature must be a valid BIP340 signature over the complete transaction digest.

Agreement uses exactly one of these witness shapes:

- `Left(Left((sender_signature, recipient_signature)))`
- `Left(Right(Left((sender_signature, escrow_signature))))`
- `Left(Right(Right((recipient_signature, escrow_signature))))`

Both signatures in the selected pair are checked. The pair encoding provides no slot for a third signature, and the escrow key has no solo agreement path.

The refund witness is `Right(sender_signature)`. It verifies the sender signature and requires the spending input's sequence to encode a block-based relative lock of at least 1000 blocks, with transaction version 2 or later. The lock is checked on the current input.

SimplicityHL can enforce a minimum relative delay, but cannot read UTXO age or impose an upper deadline on the agreement path. Consequently, agreement remains possible after the 1000-block delay; this is an approximation of a strict “agreement before, refund after” deadline. The refund path enforces the requested delay.