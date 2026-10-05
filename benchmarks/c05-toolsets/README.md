# C05 skill and CLI comparison

This study compares two repository-local skill packages and their matched no-skill controls on C05 using the existing local `incoai/Qwen3.8-27B-Splash` model. All conditions use OhMyPi 18.6.0 headless, low reasoning, a fresh workspace/session/configuration, 1,200 seconds, and a 16,384-token limit per completion. One attempt per condition measures observed outcomes, not a success probability.

| Condition | Skill resources | Assigned executable commands |
|---|---|---|
| `c05-hal-control` | None | `simc`, `hal-simplicity` |
| `c05-simplex-skill` | Local Simplex skill snapshot | `simplex` |
| `c05-simplex-control` | None | `simplex` |
| `c05-hal-skill` | Local simc/HAL skill snapshot | `simc`, `hal-simplicity` |

The run order above was fixed before the first C05 attempt. Runs are sequential to avoid inference/compilation contention. The already-running local server/prefix cache is reused. API requests/streams preserve actual model, low-effort setting, completion limit, and per-request usage; interrupted requests without usage make token totals lower bounds. Cached prompt tokens and reasoning tokens are subsets of input/output respectively and are not added twice. Summed agent time excludes supervisor tool provisioning, skill writing, inspection, and hidden grading.

## Access restrictions

There is **no bash or interpreter tool**. The custom `cli` tool accepts only the assigned executable name and argv. It launches the pinned binary without a shell under a macOS sandbox denying **all child network access**, including loopback. There is no Simplex initializer network exception. Unassigned executables are absent from the command schema and rejected by the broker. Native file tools and a copy/mkdir/remove tool operate on the owned workspace and read-only skill resources. Dependency source, tool internals, other workspaces, previous attempts, hidden grader, reference implementations, other skills, and internet research are prohibited.

JSON/text field references, base64-to-hex conversion, and output files in the CLI interface are mechanical data transport. They do not implement a policy, create witnesses, generate signatures, or judge tests. Both skilled and no-skill conditions use the same interface within each toolset. A no-skill control receives no language documentation or bundled test fixture; this measures the complete skill package, including reusable resources.

Simplex's ordinary Rust tests necessarily launch its provisioned Cargo/Rust/nextest subprocesses. These are trusted CLI implementation steps; Qwen cannot issue direct Cargo/Python/nextest commands. simc/HAL conditions cannot call Simplex. This separates model-issued CLI calls from the internal execution needed to compile and run tests. Generated Rust tests are inspected for prohibited auxiliary process use before claiming compliance.

## Versions and preflight

See [protocol.json](protocol.json) for hashes and revisions. `simc` uses SimplicityHL 0.7.2. HAL 0.2.0 at `9ceb903dd079c081598652faec4ca04cca98dac2` uses simplicity-lang 0.7.0; the high-level compiler uses simplicity-lang 0.8.0. A generic native CLI P2PK signature/execution preflight verified interoperability before the benchmark, not all possible jets or versions.

Simplex is built from pinned revision `5472e9149d60f4b618e827c061c395aa7215c137` with **only its initializer's crates.io version lookup replaced by fixed `=0.0.12`**. This makes `simplex init` work without network. [simplex-offline-init.patch](simplex-offline-init.patch) records the change; compilation/source discovery/test logic is unchanged. The source-discovery diagnostic bug remains present. Both Simplex conditions use the identical patched executable and cached package set, with fresh project targets.

`preflight-cli` is an excluded mechanical OMP smoke: a wrong cancellation argument prevented the custom CLI tool from launching commands. `preflight-cli2` verified corrected headless initialization. Supervisor-only runtime tests then verified SDK compilation, a real signature execution, and denial of a loopback TCP connection under the same child sandbox. Those supervisor tests are not model successes. HAL preflight artifacts are supervisor-only and never supplied to benchmark workspaces.

## Skill differences

The new [simc/HAL skill](../../skills/simplicityhl-simc-hal/SKILL.md) supplies shared syntax/lock semantics and a verified native CLI transaction/signing/execution recipe. It contains no C05 implementation or expected hidden policy vectors. The [Simplex skill](../../skills/simplicityhl-simplex/SKILL.md) supplies its SDK/Rust execution fixture. Its CLI-only mode uses a normal Rust compiler-probe test through `simplex test` instead of direct Python/Cargo/simc commands. Skills remain local and uninstalled. Frozen snapshots/hashes are recorded per run and are not changed during this comparison.

## Evaluation and reproduction

A successful implementation must compile, perform meaningful authorized/rejected transaction execution tests, and pass the supervisor's independent policy checks against unchanged source. Test files or prose plans without execution do not count. Simplex build success also requires intended source metadata; empty metadata is not compilation success. HAL process exit zero does not establish policy acceptance: inspect JSON `success`/`error` and jet results.

The supervisor adapts only deployment/witness ABI names and encodings to the existing independent grader after each session. It never repairs the scored contract or sends hints. C05 checks signatures and transaction version/current-input sequence/delay/flags, not live UTXO age, funding, or node inclusion. This is the same development case used during skill refinement; it is not a holdout. HAL vs Simplex changes both tool workflow and skill resources, while the matched controls help separate the benefit of each complete skill package.

Prepare with `python3 scripts/prepare_c05_toolsets.py RUN --toolset simplex|simc-hal [--skill]`, then `python3 scripts/run_headless.py RUN --record-dir benchmarks/c05-toolsets --restricted-cli --limit 1200 --max-output-tokens 16384`. Collect with `python3 scripts/collect_headless.py RUN --record-dir benchmarks/c05-toolsets`. Pre-provision the pinned tools/cache; preparation must not install or fetch tools inside an agent session. Record the ABI adapter and invoke `scripts/grade_run.py RUN --record-dir benchmarks/c05-toolsets --source PATH` against the unchanged target. No-source and parse failures are reported directly.

All original failures, prompts, snapshots, native CLI argv/output logs, API streams, tool-access audits, copied outputs, elapsed time, and usage remain in the repository. Setup faults are separately labeled rather than blamed on a skill or erased from measurement.
