# C05 three-party escrow

The `SPEND` witness selects one of four paths using nested `Either` values:

- `Left(Left((sender_sig, recipient_sig)))`
- `Left(Right((sender_sig, escrow_sig)))`
- `Right(Left((recipient_sig, escrow_sig)))`
- `Right(Right(sender_sig))` for sender recovery

Each signature is BIP-340 over the transaction's `jet::sig_all_hash()`. The sender recovery path additionally enforces `RELATIVE_DELAY` using the current input's sequence; it is 1,000 blocks in `simf/escrow.args`. The other three paths do not impose this delay. There is no escrow-only path.

The key argument file is `simf/escrow.args`. Its sample keys correspond to private keys 1, 2, and 3 respectively; replace them with independent production keys. The witness files under `witnesses/` document each path. Their zero-valued signatures are serialization placeholders, not valid authorizations; replace them with 64-byte BIP-340 signatures generated for the exact transaction being authorized.

Build the Rust artifacts from this project directory with:

```sh
../../toolbox/run simplex build
```

Relative timelocks have two layers: the contract validates the declared BIP68 sequence, while consensus validates that the configured number of blocks have actually elapsed since the input was confirmed. A successful contract-level check does not make an early transaction consensus-final.

## Validation scope

The Rust tests cover the acceptance/rejection policy matrix, generated selector source, argument instantiation, and witness serialization. They do not execute signed transactions in the Simplicity VM. The supplied toolbox includes Simplex build/test commands but not standalone `simc` or `hal-simplicity` binaries. The Simplex test context is exercised, but no transaction is signed, broadcast, or mined for the 1,000-block threshold.
