# C02 single-key hash commitment

This SimplicityHL contract authorizes a spend only when the spender reveals a public key whose SHA256 hash matches the deployment parameter and provides a valid BIP340 signature from that key over the complete transaction digest.

## Parameter

- `EXPECTED_PUBKEY_HASH` (`u256`): deploy with `0x132f39a98c31baaddba6525f5d43f2954472097fa15265f45130bfdb70e51def`.

The contract hashes the revealed 32-byte x-only public key using SHA256, then compares the result with this parameter.

## Witnesses

- `public_key` (`Pubkey` / `u256`): the 32-byte x-only public key.
- `signature` (`Signature` / `[u8; 64]`): a BIP340 signature over `jet::sig_all_hash()` for the spending transaction.

## Spending path

There is one path: reveal the matching key and prove control of it with the transaction signature. A hash mismatch or invalid/missing signature rejects the spend.