The 2-of-3 contract is built and its 13 offline execution tests all pass.

**Interface**
- Source: `contract/simf/contract.simf`. Keys A, B and C are literals in `main`, so they are fixed at deployment, not supplied by the spender.
- Witnesses: `SIG_A`, `SIG_B`, `SIG_C`, each `Option<Signature>`.
- Each present signature is checked with `jet::bip_0340_verify((pk, jet::sig_all_hash()), sig)` against its own slot's key. A failing check rejects immediately.
- After verification, the count of present signatures must equal exactly 2 (`jet::eq_8`). The additions use `jet::add_8` with carry checks.
- The contract has no timelock, output, asset or fee checks, since none were requested.

**Validation**
- `simplex build` exited 0. `src/artifacts/metadata.json` lists `contract.simf` with a CMR, so the entrypoint is covered.
- `simplex test --no-simplex --show-output`: 13 passed, 0 failed.
- The tests run the real Simplicity execution path with the fixture from `skill/assets/contract_test_fixture.rs`, copied unchanged to `tests/common/mod.rs`. Signatures are over the actual transaction digest.
- Acceptance: every two-signature pair, and all 8 presence subsets checked, accepting only the 2-present subsets.
- Rejection: zero, one (each slot), and three valid signatures; two valid plus an invalid third; an invalid signature in any present slot; a signature from the wrong key; a transaction altered after signing. These all fail at the `execution` stage. A missing `SIG_A` witness fails at `satisfaction`.
- A test confirms that the fixture's secrets 1, 2 and 3 derive exactly A, B and C, so the valid-signature tests really use the fixed keys.
- Timelock fields (locktime, sequence, version) do not affect acceptance, as intended.

**Changes to the scaffold**
- Replaced `Simplex.toml` with the minimal `[build]` section from the reference.
- Removed the sample `simf/p2pk.simf` and `tests/p2pk_test.rs`.
- Added `hex = "0.4"` to `[dev-dependencies]`.

**Limitations**
- I did not run `cargo check --offline`; the instructions restrict me to the Simplex CLI. The generated bindings were compiled as part of `simplex test`.
- Tests run offline in the transaction environment. They do not cover chain inclusion, regtest broadcast, or funded UTXO conditions.
- The metadata CMR uses the build's default arguments; the deployment CMR for these keys is not separately derived.
- The contract does not constrain outputs or amounts, so passing it does not by itself guarantee economic safety for a shared account.

Project: `/private/tmp/claude-501/-Users-brenorb-code-PROJECTS-BLOCKSTREAM-smp-skills/63e87847-b175-4ea0-ab77-53f4a0cce17b/scratchpad/bench/runs/v1/c03-r3/contract`