The vault is built and all 27 offline execution tests pass.

**Project:** `/private/tmp/claude-501/-Users-brenorb-code-PROJECTS-BLOCKSTREAM-smp-skills/63e87847-b175-4ea0-ab77-53f4a0cce17b/scratchpad/bench/runs/v2/c09-r1/contract`
- `simf/contract.simf`: the spending program. `simplex build` exits 0, and `src/artifacts/metadata.json` lists `contract.simf` with a CMR.
- `tests/common/mod.rs`: the skill's fixture, copied unchanged.
- `tests/contract.rs`: the acceptance and rejection tests.
- I removed the generated `p2pk` scaffolding, set `Simplex.toml` to the skill's minimal `[build]` section, and added `hex = "0.4"` under `[dev-dependencies]` for the fixture.

**Interface**
- Keys are literals: A (`79be…1798`) for inheritance, B (`c604…9ee5`) for cold, C (`f930…36f9`) for refresh. The program takes no deployment parameters.
- One witness, `VAULT_ACTION: Either<Signature, Either<Signature, Signature>>`:
  - `Left(sig)`: inheritance, verified with A.
  - `Right(Left(sig))`: cold spend, verified with B.
  - `Right(Right(sig))`: refresh, verified with C.
- Every signature is BIP340 over `jet::sig_all_hash()`.

**Conditions as implemented**
- Inheritance: `version >= 2`; bit31 clear, bit22 clear (both checked with explicit bit jets), and `low16 >= 25920`, all on `current_sequence()`. No aggregate relative-distance check.
- Cold: signature only.
- Refresh: `num_outputs == 2`; `output_script_hash(0) == current_script_hash()`; `output_is_fee(1)` is true. No checks on output0 amount or asset, fee amount, or fee asset.

**Validation**
- `simplex test --no-simplex --show-output`: 27 tests run, 27 passed, exit 0.
- Acceptance cases cover each branch at the 25920 boundary and above, the executing input versus other inputs, version 3, nonzero locktime, changed output amounts, and a non-zero-amount fee asset on output1.
- Rejection cases cover: sequence below threshold; bit31 or bit22 set; version 1; wrong key; invalid signature; signature not covering sequence or outputs; wrong output count (0, 1, 3); changed output0 script; non-empty output1 script.
- Every `rejects()` asserts the failure came from program execution.
- The fixture keys match the task's A, B and C literals (test `fixture_keys_match_task_literals`).

**Limitations**
- Execution tests only. I did not run a regtest fund-and-spend, so this shows the program's acceptance under the simulated transaction environment, not node inclusion or consensus.
- Timelocks are lower bounds only. The vault has no expiry; a key-A inheritance spend stays valid after the delay, and the cold branch is always usable with key B.
- Refresh leaves output0's amount and asset unchecked, as requested, so value can leave through the fee output. Likewise, nothing constrains the fee's size or asset.
- Cold spend has no constraints at all, so a cold-key spend can also satisfy any refresh-shaped transaction. That is the requested behaviour.
- The keys are the fixture's sample keys (secrets 1 to 3). Real deployments need their own keys.