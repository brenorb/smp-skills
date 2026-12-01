# C05 three-party escrow

`simf/escrow.simf` implements a 2-of-3 spend with a sender-only delayed refund.
The sender, recipient, and escrow x-only public keys and the block delay are
compile-time parameters in `simf/escrow.args`. The included keys are test keys
for private scalars 1, 2, and 3; replace them for any real deployment.

## Spend interface

- For an immediate cooperative spend, set `REFUND_SIGNATURE` to `None` and
  provide exactly two valid signatures in `COOPERATIVE_SIGNATURES`, at their
  matching positions `[sender, recipient, escrow]`.
- For a sender-only refund, set `REFUND_SIGNATURE` to the sender's valid
  signature and use a block-based input sequence of at least `1000`. The
  transaction version must be at least 2. Elements/Bitcoin consensus also
  enforces that the UTXO itself has actually aged by the relative delay.

The cooperative branch counts present signatures and requires exactly two.
Each supplied signature must verify against its corresponding key and the
transaction's `sig_all_hash()`. A sender-plus-escrow pair is allowed; an escrow
signature without another valid participant signature is insufficient.

## Build and checks

The project uses SimplicityHL 0.7.2 and Simplex 0.0.12. Run from this folder:

```sh
cargo install simplicityhl --version 0.7.2 --offline --root .tools
export PATH="$PWD/.tools/bin:$PATH"
simplex-offline build
simplex-offline test --show-output
```

`tests/escrow_test.rs` checks that the generated contract ABI includes all four
parameters and both witness fields, and that changing the delay changes the
contract CMR. The local test run completed successfully. The supplied toolbox
does not include `hal-simplicity`, so this run did not construct and execute
signed acceptance/rejection spend transactions; those still need exercising
with a transaction builder and signer against Elements regtest before use.
