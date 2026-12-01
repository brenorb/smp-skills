The contract compiles and all 28 offline execution tests pass: 6 acceptance and 22 rejection. Nothing was run on regtest, so there is no blockchain-consensus validation.

**Project:** `contract/` (created with `simplex init contract`)
- `simf/contract.simf`: the spending program.
- `src/artifacts/metadata.json` lists `contract.simf` with CMR `fc6fc22d8e078cdf2a232879c7b9188713eb42e3d4be66539c0bacec4bdfaab6`.
- `tests/contract.rs`: the test suite. `tests/common/mod.rs` is the fixture, copied unchanged.
- I removed the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs`, and set `Simplex.toml` to the skill's `[build]` section.
- I added `hex = "0.4"` to `[dev-dependencies]` by editing `Cargo.toml` directly, not with `cargo add`.

**Interface**
- No deployment parameters. The key is the literal `A = 0x79be667e…1798`.
- One witness: `SIG: Signature`, a 64-byte BIP340 signature over the custom digest.
- The program calls `jet::bip_0340_verify((A, D), SIG)`, where `D` is the digest below.
- `D = H(P || BE32(current_sequence) || annex_encoding || input_utxo_hash(i) || outputs_hash || issuances_hash || output_surjection_proofs_hash)`
  - `P = G || G || BE32(version) || BE32(lock_time) || tap_env_hash`
  - `annex_encoding` is `00` when there is no current annex, or `01 || current_annex_hash` when there is one.
  - `i` is `current_index`, used only to select the UTXO hash. No outpoint and no index bytes are included.

**Validation**
- Acceptance: the default transaction; a nonzero genesis hash; a present annex; a confidential output; a changed current outpoint; and changed other-input outpoint and UTXO data. Every change that the spec omits is accepted.
- Rejection, one per committed field:
  - Signature forms: another key's signature, an invalid signature, and a `sig_all_hash` signature by key A.
  - Header and environment: sequence, version, lock time, genesis hash, and internal key (through `tap_env_hash`).
  - Current input: asset, amount, script, issuance, and annex, whether added, removed or changed.
  - Outputs: amount, script, an added output, and a confidential output.
  - Surjection proof alone.
  - Other input's issuance, and an added input.
- The expected digest in the tests is rebuilt from native jets, not from the contract code. It uses test secret 1, whose key is A.

**Limitations and open points**
- **Possible typo in the spec:** the request says `P = G || G || …`. I implemented it literally, with `G` twice. If a different second field was intended, change one line in `current_digest`.
- **Replay:** the digest omits the outpoint, so a valid signature is reusable on any other spend whose committed fields match. This is what the request asks for.
- **Shared assumptions:** the tests and the contract were both written from the same field list in the spec, so a misreading would appear in both.
- **Not verified:** consensus inclusion and regtest spends. The fixture also does not verify confidential proofs; it only checks their format.