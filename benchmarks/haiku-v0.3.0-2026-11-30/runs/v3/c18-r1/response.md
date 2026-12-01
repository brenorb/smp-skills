The contract is built and all 28 offline execution tests pass. The project is at `contract/` inside the workspace.

**Interface**
- Source: `contract/simf/contract.simf`. No deployment parameters. Key A is the literal `0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798`.
- Witness: `SIG: Signature`, a 64-byte BIP340 signature over the custom digest.
- Digest: `H(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || output_hash(i) || BE32(i))`, with `i = current_index`.
- The program requires `output_hash(i)` to exist, using `unwrap`. Other outputs, issuances and surjection proofs are not committed.

**Validation**
- `simplex build` succeeded and generated `src/artifacts/contract.rs` and `metadata.json` with the `contract` entry.
- `simplex test --no-simplex --show-output`: 28 passed, 0 failed.
- Acceptance tests cover the default transaction, height and time locktimes, versions 1 and 3, a second input at its own index, a changed other output, an issuance change, a confidential indexed output, and a changed surjection proof.
- Rejection tests check each committed field: indexed output amount, script, asset, nonce, range proof, and confidentiality; an added input; the executing input's UTXO amount; sequence; annex; locktime; version; genesis; internal key; executing index; a missing indexed output; a wrong key; an invalid signature; a `sig_all_hash` signature in place of the custom digest; and a signature over a different digest. Every rejection is checked at the execution stage.

**Notes and limitations**
- Literal spec: I implemented `P = G || G || ...` exactly as written, so the genesis hash appears twice. If you meant a different prefix, that is a one-line change.
- `jets.md` lists `lock_time()` as returning `Lock`, but the compiler types it as `u32`, and the locktime test confirms it is the raw value.
- Tests are offline execution only, via the bundled fixture. Nothing was broadcast or run on regtest, so node inclusion and consensus were not exercised.
- The fixture's range and surjection proofs are structurally formatted filler and are not cryptographically verified. The 675-byte range-proof length was chosen to satisfy `from_slice`.
- By design, anyone holding key A's signing key can authorize a spend, and other outputs can change freely after signing.
- Project changes beyond the spec: `hex = "0.4"` was added to `[dev-dependencies]`, the sample `p2pk` files were removed, and `src/lib.rs` keeps `pub mod artifacts;`. A temporary diagnostic test was created and removed.