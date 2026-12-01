The contract compiles, but the test coverage is incomplete. No acceptance test exists, so the signing path is unverified.

**Blocking gap: C15 spec not available.** The request says to use "the same prefix and annex encoding as C15", but C15 isn't in the workspace and I can't read it. I made these choices, which you need to confirm or correct:
- **P** is a deployment parameter, `param::PREFIX: u256`. Its value must be the C15 prefix. I assumed it is a 32-byte value; if C15's prefix has a different length, the `add_32` step changes.
- **annex_encoding** is the native `current_annex_hash()`: nothing is absorbed when the annex is absent, and the 32-byte hash is absorbed when present. This is a guess at C15's encoding.

**Implemented** (`contract/simf/contract.simf`)
- Key A is the literal `79be667e…1798`.
- Message: `SHA256(P || BE32(current_sequence) || annex_encoding || outputs_hash || issuances_hash || output_surjection_proofs_hash)`, built with `Ctx8` jets.
- No outpoint, UTXO hash, current index, or other-input data is included.
- The signature is checked with `jet::bip_0340_verify((key_a, message), witness::SIGNATURE)`.

**Interface**
- Deployment parameter: `param::PREFIX: u256`.
- Spend witness: `witness::SIGNATURE: Signature`.
- Fixed: key A.

**Validation run**
- `simplex build` succeeds, and `metadata.json` covers `contract.simf` (after `simplex clean` removed the stale scaffold artifacts).
- `simplex test --no-simplex --show-output`: 2 passed.
  - `compiles_with_key_a_literal` only checks that a CMR string is non-empty. It is weak.
  - `rejects_missing_signature_witness` passes only because satisfaction fails with no witness. It is weak too.

**Not done**
- **No acceptance test.** A valid signature requires the native `outputs_hash`, `issuances_hash` and `output_surjection_proofs_hash` values. This harness exposes no way to read them. A `main() -> u256` oracle and `dbg!` both failed, and I did not build the node-level extraction route.
- **No invalid-signature or field-mutation rejection tests.** The witness-value construction I tried did not compile against the installed simplicityhl API.
- **No reuse or sequence-change tests.**
- **The copied fixture was removed.** It targets the 0.0.12 API and does not compile here.
- **Version mismatch.** The installed CLI is `Simplex 0.3.0`, but the skill says to pin `smplx-std = "=0.0.12"`. I kept `smplx-std = "0.3.0"` so the crate matches the CLI.
- **`cargo check --offline` was not run.** The instructions restricted me to `simplex test`.

**Needed from you**
1. The exact C15 prefix value and its annex encoding rule. If you give me the C15 contract, I can align the digest.
2. Whether the placeholder P in the test should be replaced with the real C15 prefix. The tests use a placeholder, not a verified value.