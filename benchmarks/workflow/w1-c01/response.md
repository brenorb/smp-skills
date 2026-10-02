Implemented C01 in [contract.simf](/Users/brenorb/code/codex/2026-10-01/luna-simplex-w1-c01/c01/simf/contract.simf).

The interface takes `PUBLIC_KEY` as a deployment parameter and `SIGNATURE` as a spend-time witness. The contract verifies a BIP340 signature from that key over `jet::sig_all_hash()`, which covers the complete transaction.

Validation succeeded: `simplex build` generated metadata containing `contract.simf`; all four execution tests passed (valid signature accepted; wrong key, invalid signature, and changed transaction rejected); and `cargo check --offline` passed. Tests use the supplied synthetic transaction fixture, so they verify contract execution, not on-chain inclusion or full consensus behavior. C01 needs no chain-height check; Simplex’s language limitation around reading current chain height does not affect this contract.
