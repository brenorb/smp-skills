The contract is implemented, compiles, and its 11 offline execution tests pass. The requested literal has no acceptance test, because I could not find or construct a transaction whose commitment equals it.

**Project:** `contract/` (created with `simplex init contract`)

**Interface**
- `simf/contract.simf` has no parameters, no witnesses and no signatures. `main()` reads `jet::version()`, `jet::lock_time()`, `jet::input_script_sigs_hash()`, `jet::num_inputs()`, `jet::input_sequences_hash()`, `jet::num_outputs()`, `jet::outputs_hash()` and `jet::current_index()` from the transaction environment.
- It hashes `BE32(V) || BE32(L) || script_sigs_hash || BE32(num_inputs) || sequences_hash || BE32(num_outputs) || outputs_hash || BE32(i)` with SHA-256 jets (116 bytes), then asserts equality with `0xae3d019b…1fc5d`.
- `simplex build` succeeded. `src/artifacts/metadata.json` covers `contract.simf` (CMR `1b9eb059…8339523e`), and the Rust binding was generated and compiled.

**Validation (`simplex test --no-simplex --show-output`): 11 passed, 0 failed**
- Compiles with no parameters or witnesses; the literal appears exactly once in executable code.
- Literal gate rejects (at execution, not compilation) the default transaction and each altered variant: version, lock time, sequence, scriptSig, a second input, a changed index, altered or extra or missing outputs.
- Pipeline check: a variant whose final gate is `eq_256(digest, digest)` accepts for nine transaction shapes. This shows every component is read and hashed without a failing jet. It is not the requested deployment.
- Gate-only check: the same transaction is accepted by the pipeline variant and rejected by the literal gate.

**Limitations**
- **No positive acceptance under the literal.** It would need a transaction whose digest equals `ae3d…`, and I have no preimage or way to invert SHA-256. The rejection tests therefore show that mismatches fail, not that a valid spend passes.
- **Rejections are not discriminating.** The literal fails for every fixture transaction, so each rejection test would pass for any non-matching transaction. The pipeline test is the only evidence that each field is wired in.
- **Native hash definitions unverified.** I did not check `input_script_sigs_hash`, `input_sequences_hash` or `outputs_hash` against an independent computation, so the commitment's semantics rest on the native jets.
- **Toolchain differs from the skill.** The CLI is Simplex 0.3.0, not the 0.0.12 the skill describes, and the initializer pinned `smplx-std = "0.3.0"`. I kept that version. The bundled fixture did not compile against it (`TemplateProgram::instantiate` and related APIs differ), so `tests/common/mod.rs` is a rewritten harness that keeps the same environment model using `CompiledProgram::new`, `satisfy`, `ElementsEnv` and `BitMachine`.
- **Not run:** `cargo check --offline` (direct Cargo is excluded in this environment; the test build already compiled the generated bindings), and any regtest or chain-inclusion check.
- Removed the initializer's sample `p2pk.simf` and `p2pk_test.rs`.