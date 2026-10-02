Implemented the C03 contract in [contract.simf](/Users/brenorb/code/codex/2026-10-01/luna-simplex-w2-c03/c03/simf/contract.simf). Its interface takes three public-key parameters (`KEY_1`–`KEY_3`) and three optional signature witnesses (`SIGNATURE_1`–`SIGNATURE_3`). Each supplied signature must verify against the transaction’s full signature digest, and the verified-signature count must equal two.

Validation passed:

- `simplex build` generated metadata for `contract.simf` and its Rust binding.
- `cargo check --offline` succeeded.
- `simplex test --no-simplex --show-output` ran 3 tests; all passed. Tests cover all eight presence combinations and invalid signatures, including an invalid signature alongside two valid ones. See [contract.rs](/Users/brenorb/code/codex/2026-10-01/luna-simplex-w2-c03/c03/tests/contract.rs).

The tests execute the predicate in Simplex’s offline transaction fixture; they do not submit a transaction to a node or verify block inclusion. The generated default-argument CMR is not the deployment commitment for actual keys; instantiate the contract with its chosen public keys to derive that commitment.
