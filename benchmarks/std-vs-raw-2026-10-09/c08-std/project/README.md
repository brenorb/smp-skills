# Holding vault

The generated Simplicity program takes deployment parameters `ORACLE_KEY` and `OWNER_KEY` (x-only BIP340 public keys). Spend witnesses are `ORACLE_HEIGHT` (`u32`), `ORACLE_PRICE` (`u64`), `ORACLE_SIGNATURE`, and `OWNER_SIGNATURE`.

It requires height >= 1000, effective transaction lock height equal to the reported height, and price >= 100000. The oracle signs the 32-byte SHA-256 digest of the ordered fixed-width encoding `u32_be(oracle_height) || u64_be(oracle_price)`. The owner signs the complete Simplicity transaction digest with BIP340.

The lock check concerns transaction locktime, not an on-chain clock visible to the program. A non-final input sequence is needed for consensus to activate an absolute height lock; consensus determines whether the transaction can be included yet. This is a spending predicate, not a chain-inclusion test.
