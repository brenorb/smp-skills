The contract compiles, but I could not execute any acceptance test for the requested digest, so the positive path is unverified.

**Project:** `contract/` (created with `simplex init contract`). The spending program is `contract/simf/contract.simf`. `simplex build` succeeds and generates `src/artifacts/contract.rs` and `metadata.json`.

**Interface**
- No deployment parameters. Key A is a literal in the program: `0x79be667e…1798`.
- One witness: `witness::SIG: Signature`, a 64-byte BIP340 signature.
- Verification: `jet::bip_0340_verify((A, D), SIG)`, where `D = H(P || BE32(seq) || annex_enc || input_utxo_hash(i) || outputs_hash || issuances_hash || output_surjection_proofs_hash)`.
- `P = G || G || BE32(V) || BE32(L) || E`, implemented literally as you wrote it.
- `annex_enc` is `00` when there is no annex, or `01 || current_annex_hash` when there is one.
- The outpoint and the explicit current index are not hashed. `i` appears only through `input_utxo_hash(current_index)`.

**Validation (`simplex test --no-simplex --show-output`)**
- 6 tests ran and passed:
  - the key-A literal matches secret scalar 1;
  - a missing witness is rejected at satisfaction;
  - a short witness is rejected at parsing;
  - a zero signature is rejected at execution;
  - a valid key-A signature over an unrelated message is rejected at execution;
  - a key-2 signature over an unrelated message is rejected at execution.
- 8 digest-dependent tests are present but `#[ignore]`d: acceptance, outpoint omission, sequence, version, locktime, output, annex, issuance, current-UTXO and leaf-CMR cases. They did not run.

**Limitations**
- **No positive acceptance test.** A SimplicityHL `main` must return unit, so the probe (`tests/probe_digest.simf`) cannot expose the digest value. Its only output was `ε`, and the test harness has no other way to read it. I did not find a way to recompute the native hashes in Rust with the APIs available.
- **Ignored tests.** They cannot run until the digest can be read out or computed natively.
- **`cargo check --offline` not run.** Direct Cargo was not permitted; `simplex test` compiled the generated bindings and the test crate.
- **Literal `G || G`.** I implemented `P` exactly as written. If one `G` was meant to be a different value, the digest changes; please confirm.
- **Signature reuse.** The message omits the outpoint and index, so a signature is valid for any input whose retained commitments match. The current contract has no other protection.
- **Test key.** Key A's secret is scalar 1, a public generator value. It is used only in tests and is not a live key.