# C05 three-party escrow

This Simplex project implements an escrow with sender, recipient, and escrow keys.

## Contract interface

`C05EscrowArguments` takes three 32-byte x-only Schnorr public keys: `sender_public_key`, `recipient_public_key`, and `escrow_public_key`. All signatures verify against `jet::sig_all_hash()`.

`C05EscrowWitness.spend` is a nested `Either` selecting the action and its exact signatures:

- `Left((sender_sig, recipient_sig))` — sender and recipient.
- `Right(Left((sender_sig, escrow_sig)))` — sender and escrow.
- `Right(Right(Left((recipient_sig, escrow_sig))))` — recipient and escrow.
- `Right(Right(Right(sender_sig)))` — sender alone, with transaction version at least 2 and a block-based input sequence of at least 1,000.

The three immediate paths verify exactly the two selected signatures. The refund path verifies only the sender signature and applies the relative-distance rule. The escrow key has no single-key spend path.

## Build and test

From the workspace directory, run:

```sh
./toolbox/run sh -c 'cd project/c05-escrow && simplex-offline build'
./toolbox/run sh -c 'cd project/c05-escrow && simplex-offline test --show-output'
```

The integration test executes the compiled program with signatures made by three distinct Simplex test signers. It accepts all three two-key combinations at sequence 0 and the sender refund at sequence 1,000. It rejects an incorrectly keyed pair, a sender refund at 999 or a time-based sequence, and an escrow signature used alone.

The test exercises Simplicity program execution against constructed transaction environments. It does not broadcast transactions or wait 1,000 blocks, so it verifies the contract's signature and declared-sequence checks, while actual elapsed-block enforcement remains the Elements/BIP68 consensus rule.
