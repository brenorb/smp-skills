# Single-key transaction signature gate

## Parameter and witness

- `PUBKEY` is the deployment public key, an x-only 32-byte `Pubkey`.
- `SIG` is the spend-time 64-byte Schnorr `Signature` witness.

## Spending path

There is one path: the witness must contain a valid BIP340 signature from `PUBKEY` over `jet::sig_all_hash()`, the complete transaction digest. Missing or invalid signatures reject the spend.
