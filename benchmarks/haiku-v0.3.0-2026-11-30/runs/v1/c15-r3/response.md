The contract builds and all 8 offline tests pass, but there is no positive acceptance test. The suite only checks rejections, so it does not show that a valid signature over the specified digest is accepted.

**Project:** `contract/` (created with `simplex init contract`). The spending program is `contract/simf/contract.simf`. I removed the scaffold `p2pk.simf` and the dummy `todo!()` test.

**Interface**
- No deployment parameters. Fixed key A is the literal `0x79be667e…1798`, hardcoded in the program.
- One witness: `witness::SIGNATURE: Signature`.
- Verifies `jet::bip_0340_verify((A, digest), SIGNATURE)`, where `digest = SHA256(P || BE32(seq) || annex_enc || input_utxo_hash(i) || outputs_hash || issuances_hash || output_surjection_proofs_hash)`.
- `P = G || G || BE32(V) || BE32(L) || E`, using `genesis_block_hash`, `version`, `lock_time`, `tap_env_hash`. I implemented `G || G` literally as written; if you meant `G || E`, that is a one-line change, and I have not checked which you intended.
- `annex_enc` is `0x00` when `current_annex_hash` is `None`, otherwise `0x01 || annex_hash`.
- `input_utxo_hash(current_index)` returns an `Option`, which I unwrap.

**Validation**
- `simplex build` exits 0. `metadata.json` lists `contract.simf` with CMR `6a0c49ea…0176`, and `src/artifacts/contract.rs` was generated.
- `simplex test --no-simplex --show-output` ran 8 tests, all passed. They are in `tests/contract.rs` and use the copied fixture at `tests/common/mod.rs`, with `hex` added as a dev-dependency.
  - Rejections, each at the expected stage: zero signature, key-A signature over `sig_all_hash` (fixture `@SIG1`), signatures from keys 2–8, and changed locktime/version/sequence/other-input/altered-output cases.
  - Witness errors: missing witness gives `satisfaction`, malformed witness gives `witness-parsing`.
  - One sanity test confirms the fixture's key 1 signs `sig_all_hash` for key A.

**Limitations**
- **Acceptance is unverified.** The fixture signs its own `sig_all` digest, not the contract's digest. The tests have no way to compute the contract's digest: `tap_env_hash`, `input_utxo_hash`, `outputs_hash`, `issuances_hash` and the surjection hash are not computable in test code here, and I found no jet or primitive that exposes the digest value. A correct program and a program that always rejects would pass the same tests. Acceptance needs a test that signs the program's own digest.
- Jet names were found by build diagnostics, not by documentation. The skill's jet table did not list these.
- Reuse is as specified: the digest omits the outpoint, so a signature is valid for any spend whose retained commitments match. This is intentional per your request, but it means a signature can be replayed across UTXOs with equal commitments.
- I did not run `cargo check --offline`, since direct Cargo was not permitted. `simplex test` compiled the crate and bindings.