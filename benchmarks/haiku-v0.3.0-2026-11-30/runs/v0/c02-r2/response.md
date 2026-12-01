The contract is built and its suite passes: 9 of 9 offline execution tests, with acceptance and rejection cases.

**Important finding:** the pinned hash `132f39a9…e51def` is SHA-256 of fixture key 1's x-only key, which is `79be667e…1798`, the public secp256k1 generator x-coordinate (sample key `A`). Anyone who knows that key can spend this contract. The literal is only safe as a test vector, not as a live policy. I did not change the hash, since you specified it.

**Interface**
- Program: `contract/simf/contract.simf`, no deployment parameters. The 32-byte expected hash is a literal in the program.
- Witnesses: `PUBLIC_KEY: Pubkey` (32-byte x-only key) and `SIGNATURE: Signature` (64 bytes).
- Logic: SHA-256 the 32 raw key bytes, assert equality with the literal, then `jet::bip_0340_verify((pk, jet::sig_all_hash()), sig)`.
- Generated binding: `simplex_contract::artifacts::contract::ContractProgram`, witness struct `ContractWitness { public_key, signature }`. `simplex build` covers `contract.simf` in `metadata.json`.

**Validation** (`simplex test --no-simplex --show-output`, run from `contract/`)
- Acceptance: pinned key 1 with its own valid signature over the real digest, including non-default locktime, sequence and version.
- Hash rejections: keys 2–8 with their own valid signatures, and an all-zero key.
- Signature rejections: key 1 with signatures from keys 2–8, an all-zero signature, and an output altered after signing.
- Fixture checks: key 1 hashes to the literal; keys 2–8 do not.

**Deviations and limitations**
- I did not pin `smplx-std` to `=0.0.12` as the skill says. That version needs crates missing from the offline cache, so I kept the initializer's `0.3.0` (SimplicityHL 0.9.0).
- The bundled fixture did not compile against that API, so I adapted it in `tests/common/mod.rs`. It keeps the key derivation, `pubkey_hash`, the transaction environment and the sighash signing, but drops the generic parameter and witness-type handling, since this contract has neither.
- I did not run `cargo check --offline` directly, since the task limits me to the Simplex CLI. `simplex build` and `simplex test` compiled the bindings.
- Execution tests only. There is no regtest or chain inclusion check, and the default-argument CMR in the metadata is not a deployment commitment.
- The policy has no timelock, count, output or fee rules, as requested.