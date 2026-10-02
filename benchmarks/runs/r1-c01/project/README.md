# Single-key transaction authorization

## Parameter and witness

- `PUBKEY` is the deployment public key: a 32-byte x-only BIP340 key (`u256`).
- `SIG` is the spend-time 64-byte BIP340 Schnorr signature.

## Spending path

The only path verifies `SIG` against `PUBKEY` and `jet::sig_all_hash()`, the complete Simplicity transaction digest. A missing or invalid signature rejects the spend.