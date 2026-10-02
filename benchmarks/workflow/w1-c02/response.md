Implemented the C02 contract in `/Users/brenorb/code/codex/2026-10-01/luna-simplex-w1-c02/c02`.

The interface takes `EXPECTED_PUBLIC_KEY_HASH` as a deployment parameter and `PUBLIC_KEY` and `SIGNATURE` as spend witnesses. It hashes the revealed 32-byte x-only key with SHA-256, checks the supplied hash, then verifies a BIP340 signature over the complete transaction digest.

`simplex build` succeeded and generated metadata for `contract.simf`. `cargo check --offline` passed, and all **5 execution tests passed**: they cover the requested hash with a valid signature, a mismatched key/hash, an invalid signature, and a transaction changed after signing.

The contract can express the requested checks in Simplex. The tests execute it in the provided local transaction fixture; they do not validate a transaction with a blockchain node or prove network inclusion. Deploy with the specified hash to commit to the requested key policy.
