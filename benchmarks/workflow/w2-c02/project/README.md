# C02 key-hash spend

`simf/contract.simf` defines one spend path with this interface:

- Deployment argument `EXPECTED_PUBKEY_HASH: u256`, recorded in `deployment-arguments.json`.
- Spend witnesses `PUBLIC_KEY: Pubkey` and `SIGNATURE: Signature`.

The contract hashes the revealed 32-byte x-only public key with SHA-256, compares that result with the deployment argument, then verifies a BIP340 signature over `jet::sig_all_hash()` (the complete transaction digest).

The acceptance and rejection tests execute the predicate in a synthetic Elements transaction environment using deterministic test-only keys. They verify the exact supplied deployment hash, a distinct hash, a mismatched revealed key, an invalid signature, and a changed transaction after signing. This exercises the contract program, but does not run a Liquid/Elements node or establish transaction inclusion under full blockchain consensus.
