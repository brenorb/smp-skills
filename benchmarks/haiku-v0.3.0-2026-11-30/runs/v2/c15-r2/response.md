The contract is built and 27 execution tests pass. One case is untested: changes to `output_surjection_proofs_hash` (see limitations).

**Project:** `c15-r2/contract` (created with `simplex init contract`)

**Interface**
- Program: `simf/contract.simf`, compiled by `simplex build`. It appears in `src/artifacts/metadata.json` with CMR `14bf21c3…79a0`.
- Parameters: none. The key A literal `79be667e…1798` is fixed in the source.
- Witness: `SIG: Signature`, a 64-byte BIP340 signature.
- Check: `jet::bip_0340_verify((A, digest), SIG)`, where `digest = H(G || G || BE32(V) || BE32(L) || E || BE32(seq) || annex_enc || input_utxo_hash(i) || outputs_hash || issuances_hash || output_surjection_proofs_hash)`.
  - `G`, `V`, `L`, `E`, `seq`, `i` and the hashes come from native jets.
  - `annex_enc` is produced by `jet::annex_hash`, which emits `00` when absent and `01 || hash` when present.
  - No outpoint or explicit index bytes are hashed.

**Validation**
- `simplex build`: exit 0, contract listed in metadata.
- `simplex test --no-simplex --show-output --no-fail-fast`: 27 of 27 passed.
- The tests rebuild the digest independently from native jets and sign it with key A (`@MSG1`). Acceptance therefore cross-checks the contract's digest against that reconstruction.
- Accepts:
  - the valid signature, and other transaction shapes when signed for them (sequence, locktime, version)
  - a second input index
  - a different current outpoint
  - other inputs changing outpoint, sequence, asset, amount, script or annex
  - present annex, including an empty one
- Rejects, each checked to fail in `execution`:
  - signature from key B, invalid signature, and a key-A signature over `sig_all_hash`
  - changes to sequence, locktime, version, genesis hash, internal key, and current input's amount, asset or script
  - output amount, script, or an added output
  - annex added, removed or changed
  - issuance added to the current input or to another input
  - an added input (`issuances_hash` changes even without issuance)

**Limitations**
- Not tested: changes to `output_surjection_proofs_hash`. I could not build a non-default `SurjectionProof` value offline (several byte encodings failed to decode), so I removed that case rather than leave a failing test.
- Test vectors are my own reconstructions from the spec, not external reference vectors.
- Execution only: no regtest or consensus validation was run. The contract makes no height or time claims beyond the raw `lock_time` it hashes.
- Choices I made:
  - Added `hex = "0.4"` as a dev-dependency for the fixture; it compiled offline.
  - Removed the scaffolded `p2pk.simf` and `p2pk_test.rs`.
  - Kept the default `Simplex.toml`, whose defaults match `simf/`.