# C02 public-key hash spend

## Deployment parameter

Set `EXPECTED_PUBKEY_HASH` to `0x132f39a98c31baaddba6525f5d43f2954472097fa15265f45130bfdb70e51def` when instantiating the contract. It is a `u256` SHA-256 hash of the revealed 32-byte x-only public key.

## Spend witnesses

- `pubkey`: the 32-byte x-only public key (`Pubkey`).
- `signature`: a 64-byte BIP340 Schnorr signature (`Signature`).

## Spending path

There is one path: the contract hashes the supplied public key and requires it to equal the deployment hash, then verifies that key's signature over `jet::sig_all_hash()`, the complete transaction digest. A hash mismatch or invalid signature rejects the spend.