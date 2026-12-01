The contract is built and all 20 offline execution tests pass.

**Project:** `scratchpad/bench/runs/v3/c14-r1/contract`, with the program at `simf/contract.simf`.

**Interface**
- No deployment parameters. The key `A` (`79be667e…1798`) is a literal in the source.
- One spender witness: `witness::SIG: Signature` (64-byte BIP340 signature).
- Digest: `H(G || G || BE32(version) || BE32(lock_time) || tap_env_hash || input_hash(i) || input_utxo_hash(i) || outputs_hash || issuances_hash || output_surjection_proofs_hash)`, with `i = current_index()`. Nothing else is hashed.
- The program checks `jet::bip_0340_verify((A, digest), SIG)` and nothing else. No signature count, output, asset, timelock or fee checks were added.

**Validation**
- `simplex build` succeeded and generated `src/artifacts/metadata.json` with a `contract.simf` entry.
- `simplex test --no-simplex --show-output`: 20 tests, 20 passed.
  - Acceptance: default tx signed by A over the digest; nonzero locktime/sequence; two-input tx signed as its own digest; changes to the other input's outpoint, sequence or amount; a confidential surjection proof signed as-is.
  - Rejection of wrong keys (`@MSG2`, `@MSG3`), an invalid signature, and a signature over the ordinary `sig_all_hash`.
  - Commitment: version, raw lock time, genesis, internal key, the executing input's outpoint/sequence/amount/script, execution index, outputs and the surjection proof each cause rejection when changed.
  - The all-input issuance absence markers: adding an ordinary second input invalidates a one-input signature.

**Limitations**
- The test digest is my own reimplementation of the spec from native jets. It is not checked against an external reference.
- Ran offline execution only. No regtest or chain inclusion was tested.
- Anyone holding key A's signing capability can spend any transaction that the digest covers. The contract has no other restrictions by design.
- Adding any ordinary input invalidates the signature, as the spec requires. Do not treat this contract as allowing input addition.
- `Cargo.toml` has a manually added `hex = "0.4"` dev-dependency, since `cargo add` was not available. The test run resolved it.
- I removed the scaffold `p2pk.simf` and dummy test. I did not verify whether `src/artifacts` still contains stale `p2pk` entries beyond the removed `p2pk.rs`.