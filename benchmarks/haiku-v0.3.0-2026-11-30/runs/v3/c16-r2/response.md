The contract is built and all 26 offline execution tests pass. The project is at `contract/` inside the run workspace.

**Interface**
- Source: `contract/simf/contract.simf`. Fixed key A is the literal `0x79be667e…1798`, so there are no deployment parameters.
- Witness: `SIG: Signature`, a 64-byte BIP340 signature over the 32-byte message below.
- Message: `m = SHA256(G || G || BE32(V) || BE32(L) || E || BE32(current_sequence) || annex_enc || outputs_hash || issuances_hash || output_surjection_proofs_hash)`, where `annex_enc` is `00` when the current annex is absent and `01 || current_annex_hash` when present.
- Nothing from the current outpoint, the current UTXO hash, or the current index is included.
- Metadata: `src/artifacts/metadata.json` lists `contract.simf`, CMR `b5fc5d70…28df7` (default arguments).

**Validation**
- `simplex build` exits 0 and produces the artifact.
- `simplex test --no-simplex --show-output` runs 26 tests, all passing. The fixture's `rejects()` also requires the failure to come from program execution, not from a fixture or witness error.
- Acceptance: key-A signature over the independently rebuilt digest, including non-final and time-based locktimes, an annex on the current input, and a confidential output.
- Rejection: signatures from other keys, invalid signatures, `sig_all_hash` signatures from key A, and a missing witness (caught at satisfaction).
- Committed fields: sequence, outputs (amount and script), issuances (including adding an input), surjection proof, version, raw locktime, genesis, internal key (tap environment), and annex presence and value.
- Omitted fields: current outpoint, current UTXO asset/amount/script, other input's outpoint/sequence/annex, and current index all accept.

**Choices and limitations**
- I implemented the `G || G` prefix as written in C15. It repeats the genesis hash, which looks unusual, but the spec says so.
- I used the `lock_time()` jet as the raw locktime. It typechecks as `u32` and the tests confirm the 4-byte encoding.
- I added `hex = "0.4"` to `[dev-dependencies]` for the fixture. I removed the sample `p2pk.simf` and its test.
- Execution uses the bundled offline fixture only. I did not run a regtest or any consensus validation, and no node was involved.
- The tests exercise the program against a transaction environment with real Schnorr signatures. Passing this predicate does not establish the full protocol's economic guarantees.