# Three-key shared account

The deployment parameters are `KEY_1`, `KEY_2`, and `KEY_3` (x-only public keys), plus `THRESHOLD`, which must be `2`. The contract checks the threshold parameter and accepts only spends with exactly two present signatures.

The spend witness has three independent optional slots: `SIG_1`, `SIG_2`, and `SIG_3`. Each is either `None` or `Some(signature)`. Every supplied signature must be a valid BIP340 signature over the complete transaction digest for its corresponding key. An invalid supplied signature rejects the spend, even if two other signatures are valid.

## Spending paths

- Any pair of keys may authorize a spend by supplying valid signatures in their two slots and `None` in the third.
- Zero, one, or three supplied signatures are rejected. A missing signature is not verified; every present signature is verified before the exact count is checked.
