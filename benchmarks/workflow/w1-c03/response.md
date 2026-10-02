Implemented the contract in [contract.simf](/Users/brenorb/code/codex/2026-10-01/luna-simplex-w1-c03/shared-account/simf/contract.simf).

The interface takes three deployment public keys (`KEY_1`–`KEY_3`) and three optional witness slots (`SIGNATURE_1`–`SIGNATURE_3`). Each supplied signature must verify against the transaction’s `sig_all_hash`; the contract accepts only when exactly two slots are present and valid. The threshold is fixed at 2.

Validation succeeded: Simplex generated metadata for `contract.simf`, `cargo check --offline` passed, and all 3 acceptance/rejection tests passed. The tests cover all eight presence combinations and invalid signatures, including an invalid extra signature ([contract.rs](/Users/brenorb/code/codex/2026-10-01/luna-simplex-w1-c03/shared-account/tests/contract.rs)).

The offline tests execute the contract with real transaction signatures in a synthetic transaction environment; they do not establish blockchain inclusion or independent consensus acceptance. SimplicityHL also cannot read current chain height or UTXO age, though neither is needed for this signature policy.
