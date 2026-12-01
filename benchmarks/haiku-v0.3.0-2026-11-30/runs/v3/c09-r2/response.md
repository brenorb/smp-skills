The vault is built and all 37 offline execution tests pass. The contract lives at `contract/simf/contract.simf`, and the test run is `simplex test --no-simplex --show-output` (37 run, 37 passed).

**Interface**
- No deployment parameters. Keys A, B and C are literals in the source.
- One spender witness, `witness::ACTION: Either<Signature, Either<Signature, Signature>>`:
  - `Left(sig)`: inheritance, key A.
  - `Right(Left(sig))`: cold spending, key B.
  - `Right(Right(sig))`: refresh, key C.
- Every branch verifies BIP340 over `jet::sig_all_hash()` with `jet::bip_0340_verify`.

**Conditions as implemented**
- **Inheritance:** `version() >= 2`; `current_sequence()` has bit31 clear and bit22 clear (`and_32` masks); `rightmost_32_16(sequence) >= 25920`. No relative-distance check.
- **Cold:** no further constraint.
- **Refresh:** `num_outputs() == 2`; `output_script_hash(0)` equals `current_script_hash()`; `output_is_fee(1)` is true. No asset, amount, fee-cap or fee-asset checks.

**Validation**
- `simplex build` succeeded and `metadata.json` lists `contract.simf`. Bindings were generated as `ContractProgram`.
- Tests use the unmodified skill fixture (copied to `tests/common/mod.rs`) and cover:
  - Inheritance: the boundary at 25920, 25919, zero, bit31 and bit22 set, final and disabled sequences, versions 0/1/2/3, another input's delay, output changes, wrong key and invalid signature.
  - Cold: accepted with no timing or version limits and with any outputs; rejected for wrong key and invalid signature.
  - Refresh: one, zero and three outputs; changed output0 script; empty output0 script; output1 with a script; wrong key; invalid signature; a changed output0 amount/asset and a non-default fee asset still accepted; a non-0x51 current script still accepted; signature coverage of outputs.

**Limitations**
- Keys B and C are not known test secrets. The fixture's key 1 is the generator point, which equals A, so the A path runs against the literal source. The B and C tests replace only that literal with test keys 2 and 3 in a copy of the source. The real B and C keys are therefore compiled in but never exercised with a signature.
- These are offline execution tests, not regtest or consensus tests. No chain-height or time upper bound is enforced, and none is claimed.
- I added `hex = "0.4"` to `[dev-dependencies]` by editing `Cargo.toml` directly, since the fixture needs it. It compiled offline.
- I removed the scaffolded `simf/p2pk.simf` and `tests/p2pk_test.rs`. `Simplex.toml` keeps the default build settings.

Project: `/private/tmp/claude-501/-Users-brenorb-code-PROJECTS-BLOCKSTREAM-smp-skills/63e87847-b175-4ea0-ab77-53f4a0cce17b/scratchpad/bench/runs/v3/c09-r2/contract`