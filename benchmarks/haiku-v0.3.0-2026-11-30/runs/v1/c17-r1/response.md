The contract compiles and the five rejection tests pass, but the acceptance path is not tested. That is the main gap.

**Interface** (`contract/simf/contract.simf`)
- No deployment parameters. Key A is hardcoded as the literal `0x79be667e…1798`.
- One witness: `witness::AUTH_SIG: Signature`.
- Message: `H(P || inputs_hash || input_utxos_hash || BE32(i))`, built with `Ctx8` streaming (`add_32` / `add_4` jets, then `finalize`).
- `P` is `G || G || BE32(V) || BE32(L) || E`, using `genesis_block_hash`, `version`, `lock_time`, `tap_env_hash`.
- `i` is `current_index`.
- Check is `jet::bip_0340_verify((A, message), AUTH_SIG)`. No output, issuance or surjection commitments.

**Interpretation to confirm:** I read the request's `P = G || G || …` literally, so `G` appears twice. If a single `G` was intended, the one-line change is removing the second `add_32(ctx, genesis)`.

**Validation**
- `simplex init contract` created the project. I removed the scaffold `p2pk.simf`, its dummy test, and its stale generated artifacts.
- `simplex build` exits 0 and `src/artifacts/metadata.json` lists `contract.simf` (CMR `90bfbf32…`, default args).
- `simplex test --no-simplex --show-output --no-fail-fast`: 5 of 5 pass in `tests/input_auth.rs`:
  - a `sig_all_hash` signature by key A is rejected (execution stage);
  - a `sig_all_hash` signature by key B is rejected (execution stage);
  - an all-zero signature is rejected (execution stage);
  - a missing witness fails at satisfaction;
  - a malformed witness fails at witness parsing.
- I did not run `cargo check --offline`, because the session allows only the Simplex CLI.

**Not validated**
- **Acceptance is not executed.** A valid key-A signature over the input digest is never tested. The harness cannot obtain the 32-byte digest: SimplicityHL `main` must be unit, so a helper program cannot return the value, and `dbg!` does not print it. The harness has an unused `Option<&str>` message path for when a method is found.
- Because acceptance is untested, the rejection tests cannot distinguish a correct digest from a wrong one.
- Field-sensitivity (version, lock time, sequence, added input, index), output-independence, and index-1 acceptance are not tested.
- The harness fixes the transaction environment and control block, so the leaf/tap-path dependence of `E` is not exercised.

**Next step:** Expose the digest through a native accessor, or add a test-only helper that can return it, then add the positive and field-sensitivity tests.