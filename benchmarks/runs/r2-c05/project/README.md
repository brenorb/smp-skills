# Three-party escrow

## Parameters

- `SENDER`, `RECIPIENT`, and `ESCROW` are deployment-time x-only public keys (`Pubkey`).
- The sender refund delay is fixed at 1000 blocks.

## Witness

Supply `PATH` as one of two alternatives:

- `Left((sender_sig, recipient_sig, escrow_sig))` selects cooperative spending. Each slot is `Some(signature)` or `None`. Every supplied signature must validate against the spending transaction, and exactly two slots must contain signatures.
- `Right(sender_sig)` selects the sender refund. The sender signature must validate, and the spending transaction's current input must use a valid block-based relative sequence of at least 1000. The transaction version must be at least 2.

## Spending paths and limitation

The cooperative path accepts any pair among the three keys, but never the escrow key alone. The refund path authorizes the sender alone once the relative delay is satisfied by consensus. The cooperative path remains available after the delay: a standalone SimplicityHL predicate cannot enforce an upper time bound or observe UTXO age, so a strict cooperative deadline is not expressible here.
