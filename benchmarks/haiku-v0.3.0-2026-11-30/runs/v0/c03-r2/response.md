The 2-of-3 contract is written, compiles, and passes 12 offline execution tests covering acceptance and rejection. The project is at `contract/` inside the workspace.

**Interface**
- Source: `contract/simf/contract.simf`. It has no deployment parameters. Keys are the fixed literals A, B and C.
- Witness: `SIG_A`, `SIG_B`, `SIG_C`, each `Option<Signature>`, in key order.
- Each present signature is checked with `jet::bip_0340_verify((key, jet::sig_all_hash()), sig)`, so an invalid present signature rejects the spend. The count of present signatures must equal exactly 2.
- The contract does not inspect locktime, version, outputs or fees.

**Validation**
- `simplex build` exits 0, and `src/artifacts/metadata.json` lists `contract.simf` with its CMR and generated binding.
- `simplex test --no-simplex --show-output`: 12 of 12 pass. They cover:
  - every two-signature combination accepts;
  - zero, one-per-slot, and three signatures reject;
  - two valid plus an invalid third rejects, as does an invalid signature in any slot;
  - a signature from the wrong key's slot rejects;
  - all 8 presence subsets, checked against the exactly-two rule;
  - a transaction altered after signing rejects;
  - a non-default locktime and version still accept.
- Rejections must fail at the execution stage. Witness-parsing or satisfaction failures would count as test failures.
- The fixture's key 1, 2 and 3 are checked by hash against the literals A, B and C, so the positive cases confirm the key mapping.

**Deviations and limitations**
- **Toolchain:** the skill pins `smplx-std = "=0.0.12"`, but the installed CLI is Simplex 0.3.0. The 0.0.12 pin could not be fetched offline, so the project uses 0.3.0.
- **Fixture:** I adapted the bundled execution fixture to the SimplicityHL 0.9 API, using compiler diagnostics to find the calls. The signing, environment and execution logic is unchanged. The fixture drops argument support, which this contract does not need.
- **Scope:** this is an execution-level test under the offline fixture. It does not cover chain inclusion, funded UTXOs, output or fee rules, or regtest/broadcast tests. The tests also do not run a standalone `cargo check --offline`; the test build compiles the generated bindings as part of the run.
- **Scaffolding:** I removed the sample `simf/p2pk.simf` and `tests/p2pk_test.rs`. `Cargo.toml` gained a `hex` dev-dependency for the fixture.