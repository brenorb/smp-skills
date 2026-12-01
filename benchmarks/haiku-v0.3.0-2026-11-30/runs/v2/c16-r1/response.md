The contract builds and all 21 offline execution tests pass.

## Result

Project: `contract/` (in the workspace). Source: `contract/simf/contract.simf`. Build artifact: `src/artifacts/metadata.json` lists `contract.simf`, CMR `1c7ec509d452dbe5d2d982b3fefa2bde1e016666acb09743b18f1ca101d5afd1`.

**Interface**
- No deployment parameters. Key A is the literal `0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798`.
- One witness: `SIG: Signature` (64-byte BIP340).
- Verifies `bip_0340_verify((A, digest), SIG)`, where `digest = H(P || BE32(current_sequence) || annex_enc || outputs_hash || issuances_hash || output_surjection_proofs_hash)`.
- `P = G || G || BE32(V) || BE32(L) || E`, with `G = genesis_block_hash()`, `V = version()`, `L = lock_time()` (raw), `E = tap_env_hash()`.
- `annex_enc` is `annex_hash(ctx, current_annex_hash())`, giving `00` or `01 || hash`.
- No outpoint, UTXO hash, current index, or other-input hash is used.

**Choices I made**
- `G || G` is implemented literally as specified, not deduplicated.
- The scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs` were removed; `Simplex.toml` uses the skill's `[build]` section.
- `hex = "0.4"` was added to `[dev-dependencies]` because the fixture needs it.

**Validation**
- `simplex build`: exit 0, contract bound and in metadata.
- `simplex test --no-simplex --show-output`: 21 tests run, 21 passed. The rejections assert the failure came from program execution.
- Acceptance: default tx, sequence × locktime grid, versions 1–3, annex present, other input's outpoint/sequence/UTXO changed, current outpoint/UTXO changed.
- Rejections: each committed field changed between signed and executed tx (version, locktime, genesis, internal key, current sequence, outputs, issuance, annex presence and content), an added input (changes `issuances_hash`), another key's signature, an invalid signature, a `sig_all_hash` signature by A, and a missing witness.

**Limitations**
- Not tested: a change to an output's surjection proof. The fixture has no proof builder, so `output_surjection_proofs_hash` is only exercised with empty proofs. The contract includes the term, but the rejection path is unverified.
- No regtest or chain-level test was run.
- Reuse rules (changed spent asset/value/script allowed only when the retained commitments are equal) are properties of the digest, not checks the contract makes.
- **Key caveat:** key A is the secp256k1 generator's x-only key, i.e. the public key for private key `1`. Its private key is public, so anyone can produce a valid `SIG` and spend any output locked to this program. Do not use it to protect real funds; a deployment needs a key whose secret is held by its owner.