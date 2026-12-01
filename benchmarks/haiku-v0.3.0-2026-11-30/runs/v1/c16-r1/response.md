The contract compiles, but its acceptance path is untested. Only 6 tests run and pass, and none of them checks that a valid signature is accepted. The 16 digest-dependent tests are ignored because the harness cannot produce a key-A signature over the custom digest.

**Project:** `contract/` (created with `simplex init contract`)
- `simf/contract.simf` holds the spending program. `simplex build` succeeds, and `src/artifacts/metadata.json` lists `contract.simf` with a CMR.
- I removed the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs`. I also added `hex = "0.4"` as a dev-dependency.

**Interface**
- No deployment parameters. Key A is a literal in the program, as the request asks.
- One witness: `SIGNATURE: Signature`, a 64-byte BIP340 signature.
- Digest: `H(P || BE32(current_sequence) || annex_encoding || outputs_hash || issuances_hash || output_surjection_proofs_hash)`.
  - `P = G || G || BE32(V) || BE32(L) || E`. I implemented the duplicated `G` exactly as C15 writes it. If that is a typo, only the second `G` should be removed.
  - `annex_encoding` is `00` when absent, or `01 || current_annex_hash` when present.
  - No outpoint, UTXO hash, current index or other-input data is committed.

**Validation (`simplex test --no-simplex --show-output`)**
- 6 passed:
  - Key-A literal matches secret 1, the generator point. This is a public test value, not a live key.
  - Invalid signature is rejected at the execution stage.
  - Signature from another key is rejected.
  - A key-A signature over the standard `sig_all_hash` is rejected.
  - Two harness controls: a standard `sig_all_hash` program accepts a valid signature and rejects an invalid one. These show the execution path works and the rejections above are not harness artifacts.
- 16 ignored, not run: acceptance for a valid digest signature, reuse with changed UTXO, annex, other-input sequence and current-index moves. Also rejections for changed sequence, locktime, version, annex, output value, extra output, issuance, surjection proof and tap-env internal key.

**Limitations**
- **Blocker:** SimplicityHL rejects a `main` that returns a value ("Main function produces no output"), so a probe program cannot return the digest to Rust. Without the digest, the harness cannot sign it. Something that exposes the environment's commitments, or a way to read a program's output value, would unblock this.
- The bundled fixture signs only `sig_all_hash`, so I did not copy it. My harness in `tests/harness/mod.rs` builds the same transaction environment but is not the bundled fixture.
- Nothing was run on a chain, and effective time/height lower bounds were not tested.
- `cargo check` was not run separately; `simplex test` compiled the generated bindings.