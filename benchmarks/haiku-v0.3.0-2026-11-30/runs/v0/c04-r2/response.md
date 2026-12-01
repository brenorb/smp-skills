The contract compiles, but I could not execute any acceptance or rejection tests. The test suite does not compile against the installed SDK, so the contract is unexecuted.

**Project:** `contract/` in the workspace, created with `simplex init contract`.

**Contract (`contract/simf/contract.simf`)**
- Deployment parameters: `param::SENDER: Pubkey` (intended value A) and `param::RECIPIENT: Pubkey` (intended value B). The A/B literals are supplied at instantiation, not hard-coded in the source.
- Witnesses: `witness::SENDER_SIG: Signature` and `witness::RECIPIENT_SIG: Option<Signature>`.
- Every spend verifies the sender signature over `jet::sig_all_hash()`.
- `Some(sig)` (cooperation) also verifies the recipient signature. There is no time restriction.
- `None` (recovery) calls `jet::check_lock_height(1000)`, which requires effective transaction lock height ≥ 1000. Cooperation stays available above that height.

**Validation**
- `simplex build` exited 0. Before I removed the scaffolded `p2pk` files, `metadata.json` listed `contract.simf` with CMR `5f3794c4…` (default arguments). A rebuild after the cleanup also exited 0; I did not re-read the metadata after that.
- `simplex test --no-simplex --show-output` fails to compile the test targets, so no test has run. The Rust errors come from the fixture (`tests/common/mod.rs`, copied unmodified from the skill) and a probe. The fixture uses an older SimplicityHL API: `TemplateProgram::new_with_unstable`, `parameters()`, `witness_types()`, and a two-argument `instantiate`. `BlockHash::all_zeros` is also missing.
- `tests/contract.rs` has 22 planned cases covering both branches, wrong-key and invalid signatures, the 999/1000 boundary, final sequences, a nonfinal second input, time-based locktime, a mutated output, and a missing sender witness. None of them has run.

**Version mismatch**
- The installed CLI is Simplex 0.3.0 (`smplx-std = "0.3.0"`, SimplicityHL 0.9.0, elements 0.27). The skill's references describe 0.0.12 and SimplicityHL 0.7.2, so they do not match the installed toolchain.
- The 0.3.0 SDK exposes `Program::new(source, args)` and `ProgramTrait::finalize(pset, witnesses, index, network)`, which needs a PSET and network. I found no offline satisfy/execute entry point through the CLI-visible API, and I'm not permitted to read the dependency source to find one.

**Limitations**
- Nothing is executed. The build confirms the source compiles and that the sender/recipient/lock logic type-checks, not that it behaves as specified.
- The 1000 bound is a lower bound. It does not expire the recovery path, and cooperation remains usable after it, as requested.
- Whether the literal A and B match fixture keys 1 and 2 is unverified. The positive tests would show it.

**Next step:** Port `tests/common/mod.rs` to the 0.3.0 SDK's execution API. That needs an offline satisfy/execute path, which I could not identify from the CLI help and compiler diagnostics. Alternatively, pin the 0.0.12 toolchain the skill describes, if it is available.