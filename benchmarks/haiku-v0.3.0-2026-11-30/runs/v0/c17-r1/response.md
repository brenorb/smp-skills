The contract compiles and builds, but I could not get a working execution test harness, so the acceptance and rejection behavior is **not validated**.

**Project:** `contract/` (created with `simplex init contract`)

**Contract:** `contract/simf/contract.simf`
- Fixed key A is a literal: `0x79be667e…1798`. It is a deployment constant, not a parameter.
- Witness: `witness::SIGNATURE: Signature`. It is the only spender input.
- Logic: builds `H(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || BE32(i))` with `sha_256_ctx_8` jets, then calls `jet::bip_0340_verify((A, msg), SIGNATURE)`.
- No output, issuance, surjection, or sequence checks are added.
- I took `P = G || G` literally as written. If you meant a different second field, tell me and I will change it.

**Validation done**
- `simplex build` succeeded. `src/artifacts/metadata.json` covers `contract.simf` (CMR `b4f1cd85…1dda`), and the Rust binding `contract.rs` was generated.
- `simplex test --no-simplex --show-output` compiles, but 1 of 5 tests fails and the other 4 do not validate anything:
  - `control_accepts_genuine_signature_by_a` fails. The harness stops before executing the program.
  - The four rejection tests pass only because the harness returns an error before the contract runs. They are vacuous and should not be counted as evidence.

**Blocker**
- The generated project uses `smplx-std 0.3.0` with `simplicityhl 0.9`, not the 0.0.12 the skill describes. The skill's fixture does not compile against this API.
- I could not find a public way to inject witness values (`WitnessValues` has no map constructor).
- Dependency internals and `dbg!` output did not expose the native digest.

**Not tested**
- Positive acceptance with a valid signature over the contract's digest. Computing that digest needs the native `inputs_hash`, `input_utxos_hash`, and `tap_env_hash` values, which this API does not expose.
- Sensitivity of the digest to inputs, sequences, UTXOs, version, locktime, and index.
- Output mutations after signing still being accepted.

**Files:** `tests/contract.rs` contains the harness and the five tests. I removed the sample `p2pk.simf` and the dummy `p2pk_test.rs`. I left `Cargo.toml` at the generated `smplx-std 0.3.0`, with a `hex` dev-dependency added.

**Next step:** Find the witness-value constructor for `simplicityhl 0.9`, then rerun. That would make the control and rejection tests real. Positive coverage still needs a way to obtain the native digest.