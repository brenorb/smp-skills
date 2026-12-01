The contract is written and compiles, and 8 offline execution tests pass. The requested digest path is not fully validated, and the C15 inputs were not available, so the contract is not ready to deploy.

**Blocker: C15 definitions missing.** The request says to use "the same prefix and annex encoding as C15", but C15 is not in the skill or the request. I could not reproduce P or the annex encoding, so I made both 32-byte deployment parameters:
- `param::PREFIX` (P)
- `param::ANNEX_ENCODING`

The annex is spend-time transaction data, so making it a deployment parameter is probably wrong. The correct C15 encoding needs to be supplied before this can be finalized.

**Interface** (`contract/simf/contract.simf`)
- Deployment parameters: `PREFIX: u256`, `ANNEX_ENCODING: u256`.
- Witness: `SIG: Signature`.
- Key A is the literal `0x79be667e…1798`.
- Digest: `H(P || BE32(current_sequence) || annex || outputs_hash || issuances_hash || output_surjection_proofs_hash)`, built with SHA-256 context `add_32`/`add_4` chunks.
- The check is `jet::bip_0340_verify((A, digest), SIG)`.
- No outpoint, UTXO hash, current index, or other-input hash is used.

**Validation** (`simplex test --no-simplex --show-output`: 8 passed, 0 failed)
- Harness controls: the same program with the digest replaced by `jet::sig_all_hash()` accepts a valid key-A signature, and rejects an invalid signature and a key-B signature. This shows the signature path works end to end.
- Requested contract rejects: a key-A signature over native `sig_all_hash`, a key-A signature over an arbitrary message, a key-B signature, an invalid signature, and a missing witness.
- `simplex build` covers `contract.simf` in metadata, and the test compile generated the Rust bindings.

**Not validated**
- Positive acceptance of the requested digest is not executed. The jet values (`outputs_hash`, `issuances_hash`, `output_surjection_proofs_hash`) are not exposed to Rust, and a unit `main` cannot output a value to read back. The test harness therefore cannot compute and sign the real digest.
- For the same reason, tests that changing the output, sequence, or input set breaks the signature are not executed. Only the wrong-message and wrong-key rejections are tested.
- I did not run `cargo check --offline` directly; the test compile covered the bindings.
- The fixture is extended in `tests/common/mod.rs` with `evaluate_digest` (signs a supplied message) and `digest_of`. `digest_of` is unused and can be removed.
- Scaffolding `p2pk.simf` and its dummy test were removed. `Simplex.toml` has only the `[build]` section.