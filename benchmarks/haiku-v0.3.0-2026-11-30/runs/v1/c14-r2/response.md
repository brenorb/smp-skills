The contract builds and all 7 offline tests pass. However, the policy's **positive acceptance path is not tested**: I could not compute the custom digest in the Rust harness, so no test shows a valid signature over the real message being accepted.

**Project:** `contract/` (created with `simplex init contract`)
- `simf/contract.simf`: the spending program. `simplex build` succeeds, and `src/artifacts/metadata.json` lists `contract.simf` with CMR `2e397bd210e332a0ec1a9d57c90d5c34a4cedfe033a24d95cffde61eb5853cd9`.
- Removed the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs`. A stale generated `src/artifacts/p2pk.rs` remains and is harmless.
- `tests/common/mod.rs` is an unmodified copy of the bundled fixture. I added `hex = "0.4"` to `[dev-dependencies]` for it.
- `skill/` and `toolbox/` are unchanged.

**Interface**
- No deployment parameters. Key A is the literal `0x79be667e…1798`, fixed in the source.
- One witness: `witness::SIG: Signature`.
- Digest: `H(G || G || BE32(V) || BE32(L) || E || input_hash(i) || input_utxo_hash(i) || outputs_hash || issuances_hash || output_surjection_proofs_hash)`, with `i = current_index()`. The contract then calls `jet::bip_0340_verify((A, digest), SIG)`.
- I followed the spec's literal `G || G` prefix. Please confirm that is intended, since it looks like it may be a typo for `G || something`.
- `input_hash` and `input_utxo_hash` return `Option`, so the contract unwraps them.

**Validation (`simplex test --no-simplex --show-output`: 7 passed)**
- Control: a sighash-based gate using the same key A and the harness accepts `@SIG1`. This checks the harness only, not the custom digest.
- Rejections, all at execution stage:
  - A valid key-A signature over `sig_all_hash` (wrong digest).
  - The same signature under four transaction variants (locktime, version, sequence, extra input).
  - An all-zero signature.
  - A signature by key B.
- Rejections at other stages: a missing witness (satisfaction) and a malformed witness (witness-parsing).

**Limitations**
- **No positive test of the real policy.** The harness exposes only the sighash midstate (`CTxEnv` fields are private). `main` must return unit, and `lt_256` does not exist, so I could not read `G`, `E`, `input_hash`, and the other jet values to build the expected digest. A valid-signature acceptance test is therefore missing, and the custom-digest composition is unverified beyond compiling.
- Addition of an otherwise ordinary input can invalidate the signature, because `issuances_hash` commits to absence markers across all inputs. I did not promise input-addition independence.
- This is a signature gate only: it constrains no outputs, amounts, assets, or fees, and passing it does not establish any ledger-level guarantee.
- I did not run a separate `cargo check --offline`. The test run compiles the generated bindings.