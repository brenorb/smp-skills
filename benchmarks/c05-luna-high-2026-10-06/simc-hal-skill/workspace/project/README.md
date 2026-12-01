# C05 three-party escrow

## Contract interface

[escrow.simf](escrow.simf) declares deployment parameters `SENDER`, `RECIPIENT`, and `ESCROW`, each a `Pubkey`. [args.json](args.json) provides local deterministic test keys; replace those values for deployment.

The spend-time witness is `SPEND`:

- `Left((Option<Signature>, Option<Signature>, Option<Signature>))` selects immediate agreement. Each present signature is checked against its corresponding deployment key and the transaction's `sig_all_hash()`; the verified signature count must equal two.
- `Right(Signature)` selects sender refund. The sender signature must verify, and the current input must have a block-based relative sequence of at least 1,000 with transaction version at least 2.

The escrow key has no standalone path. A single agreement signature fails the exact count, and the refund branch always verifies against the sender key.

Compile with:

```sh
./toolbox/run simc project/escrow.simf -a project/args.json --json
```

## Executed transaction cases

[results.json](results.json) records the compiled program and CMR, synthetic PSETs, deployment parameters, witness values, expected and actual execution outcomes, jet traces, and CLI invocation sequence for each test.

All 10 executed cases passed:

- Accepted sender + recipient and recipient + escrow agreement spends.
- Rejected one signature, all three signatures, and a sender signature placed in another participant's slot.
- Accepted sender refund at sequence 1,000; rejected it at 999.
- Rejected escrow's attempted refund signature, a disabled sequence, and a time-based sequence.

The synthetic transactions use a fake outpoint, zero asset ID, and a minimal fee output. They prove offline Simplicity execution and signature/sequence policy behavior; they do not establish funding or network inclusion.

## Limits

A relative sequence check inspects the spending transaction. It cannot independently read the input's real age; consensus enforces BIP68 maturity when a transaction is included. The local fixture uses transaction version 2.

The two-of-three agreement branch remains valid after the 1,000-block delay. Simplicity can express a minimum delay for the refund branch, but this standalone predicate cannot make the agreement path expire at that boundary.
