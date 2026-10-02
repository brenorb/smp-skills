# Three-key, two-signature account

This SimplicityHL contract accepts a spend only when exactly two of the three configured keys provide signatures valid for the complete transaction digest (`sig_all_hash`). Each signature slot is optional. A present signature is verified before it contributes to the count, so an invalid extra signature rejects the spend even when two other signatures are valid.

## Parameters

- `PK1`, `PK2`, `PK3`: the three deployment public keys (`Pubkey`, 32-byte x-only keys).
- `THRESHOLD`: `u8`, required by the contract to equal `2`.

## Witnesses

- `SIG1`, `SIG2`, `SIG3`: each is `Option<Signature>`; provide `None` or `Some(signature)` for the corresponding key. A signature is 64 bytes.

## Spending path

There is one spending path: the contract verifies every supplied signature, counts the valid slots, and accepts only when the count equals two. Thus any two keys can authorize a spend, while one key or all three keys cannot. The count is at most three, so the `u8` additions cannot overflow.
