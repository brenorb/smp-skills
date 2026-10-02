# Splash Qwen low: headless Simplex workflow benchmark

**Result: 1 of 5 complete sessions; 2 of 5 independently validated contracts.** The second correct contract finished initialization, compilation, its own execution tests, and binding checks, but reached the time limit before delivering a final report. The other three baseline cases failed to deliver the requested working contract. This skill was sufficient for two simple cases under this runner and budget, but did not produce reliable completion across the first five cases with this model.

The requested model is **`incoai/Qwen3.8-27B-Splash`**, identified from the referenced “Install OhMyPi and plug in tool” chat. Runs use **OhMyPi 18.2.9 in headless JSON mode**, the already-running local Splash endpoint, and **low reasoning**. No skill was installed or global agent configuration changed. Each case has a fresh workspace and session. All five baseline cases receive the same skill content as `skill-workflow-v3` / `56fa636`; metadata also records the preparation repository commit, which may include later runner changes without changing that skill content.

## Baseline results

Each session has a 600-second agent limit, a 630-second external backstop, and an 8,192-token limit per model completion. Time includes inference and actual tool/compiler/test execution. “Own tests” counts executed Rust test groups, not prose validation plans. Independent policy checks use the unchanged model-authored source, real Schnorr signatures, an Elements transaction environment, and the Simplicity BitMachine.

| Case / run | Time, seconds | Observed total tokens | Uncached input + output | Own tests | Independent result | Session outcome |
|---|---:|---:|---:|---:|---|---|
| C01 / `q5-c01` | 532.765 | 605,271 | 44,151 | 4 | 5/5 pass | Complete: init, build, tests, cargo check, final report |
| C02 / `q6-c02` | 600.357 | 492,544* | 47,520* | 4 | 7/7 pass | Core work complete; deadline before final report |
| C03 / `q5-c03` | 600.379 | 366,352* | 38,416* | 0 | Target does not compile | Syntax/debugging failure; deadline |
| C04 / `q5-c04` | 630.038 | 106,697* | 29,449* | 0 | No source to grade | Planning exhausted output and time budgets |
| C05 / `q5-c05` | 332.295 | 92,232 | 21,896 | 0 | No source to grade | Thinking-only completion ended at output limit |
| **Total** | **2,695.834 (44m 55s)** | **1,663,096*** | **181,432*** | **8** | **2 validated contracts** | **1 full completion / 5** |

\* Lower bounds: the final interrupted request in each of C02–C04 did not return usage. Previously completed requests are counted; an unfinished request is never silently assigned zero measured tokens. Cached prompt tokens are included in total tokens and subtracted once for uncached input plus output. Reasoning tokens are a subset of completion tokens, not an additional category to add. These are model-session measurements, not parent analysis tokens or a currency estimate.

There were **12 passing independent checks on the two delivered contracts**, not a 12/12 overall benchmark pass. C03 failed compilation; C04 and C05 have no source. The remaining policy vectors were not exercised. Exit code alone is insufficient: C05 exited zero despite delivering no project or final answer.

C01 and C02 actually invoked `simplex init`, `simplex build`, `simplex test --no-simplex --show-output`, and `cargo check --offline`, with successful nonempty tests and metadata for the intended source. Their tests cover authorized spends, wrong keys or key hashes, invalid signatures, and transaction mutation. C02 computed which deterministic fixture key matched its hash instead of repeating Luna's earlier guessed-hash error.

## Failure attribution before changing the skill

The recorded failures separate skill omissions, model mistakes, resource limits, and runner defects. A failed run is not automatically evidence that the skill is wrong, and a later passing run would not establish causality.

**C03 had two syntax errors:** a Rust-style `0u8` literal and a tuple annotation written as `(carry1: bool, s12: u8)` instead of `(carry1, s12): (bool, u8)`. The old language reference did not explicitly prohibit numeric suffixes, a narrow missing-context issue. It already gave the correct tuple syntax; that error is principally model misuse of supplied guidance. Simplex can skip bad source while building another valid file. The old skill warned about this, but its fallback was conditional on a direct compiler being available rather than supplying an executable recipe. That was a concrete workflow gap.

The agent moved its target to `/tmp/contract.simf` during debugging and left only a P2PK smoke contract in the live project. The parent preserved the original target directly from its recorded write call, verified its bytes, and graded that unchanged target. Successful compilation of the replacement smoke contract does not count as C03 completion.

A parent-only counterfactual under [diagnostics/c03](diagnostics/c03/) demonstrates the error chain: the original source fails parsing; removing only numeric suffixes still fails at the tuple annotation; correcting both grammar forms compiles and passes **13/13** policy checks with threshold 2. These files are explicitly repaired diagnostic artifacts, not agent successes, and were never supplied to the model.

**C04 and C05 stalled in planning.** They read the skill and generic fixture but never initialized a project or wrote source. The baseline provides no contract implementation from which to identify a policy-teaching defect. The actual tokenizer's low setting adds a brief-thinking instruction rather than a hard reasoning-token budget. Requests did carry `reasoning_effort: low`; long thinking therefore does not prove a configuration mismatch. [Verification record](low-reasoning-verification.json) pins the loaded frontend and tokenizer template hashes.

## Skill revision and fresh diagnostics

Local skill revision **`3c8affc`**, tagged **`skill-headless-qwen-v4`**, adds:

- Explicit bare numeric literals and a contrast between tuple `let` annotations and typed `match` payloads. The tuple wording is a compensating clarification, not a correction of previously wrong documentation.
- A generic `assets/check_source.py` helper that invokes the pinned SimplicityHL compiler from an isolated offline Cargo diagnostic package. It gives actionable source errors even if generated bindings are absent. It contains no benchmark contract policy or expected answer.
- A concrete fallback workflow that preserves the intended contract and checks its build coverage instead of replacing it with a successful smoke contract.

The helper was independently exercised against the original C03 source, the literal-only repair, and the two-error repair; it produced the expected failure/failure/success. The skill passed the skill-creator structural validator. The fixture and contract teaching examples were not replaced with benchmark solutions.

| Fresh diagnostic | Skill / budget | Result | Seconds | Observed total tokens | Uncached input + output |
|---|---|---|---:|---:|---:|
| C03 / `q7-c03` | v4; low; 8,192 tokens/completion; 600s | Deadline before project initialization; no source | 600.382 | 104,242* | 33,362* |
| C05 / `q8-c05` | Original v3; low; 16,384 tokens/completion; 1,200s | Initialized project and wrote source/tests; target fails parsing; deadline | 1,200.662 | 750,135* | 78,871* |

The C03 retry did not reach the phase where its syntax changes or compiler fallback could be tested. **No observed success improvement is claimed for v4.** The C05 diagnostic changes only the completion/time allowance while keeping the original frozen skill, to investigate truncation separately from skill content. Both diagnostics remain outside the baseline score, and all original failures remain in the record.

C05's larger allowance let a single completion use **15,187 reasoning tokens over 550.469 seconds** before calling the initializer. It subsequently wrote the escrow and 20 Rust test functions, but never invoked its tests or Cargo check. Its first build failed, and a later zero-exit build produced empty source metadata. The independent compiler rejected the unchanged final source with `Expected expression, found ,`; no policy vectors reached execution. Authored tests are therefore **20 written, 0 executed**, not 20 passing. The source repeats per-element tuple annotations contrary to the supplied `let` example, and its cooperative test witnesses use `Left(a, b, c)` instead of the source's single tuple payload `Left((a, b, c))`. These are observable model mistakes; the compiler-fallback omission described for C03 also impedes debugging. No additional policy-specific hint or repaired implementation was given to this retry. Increasing the budget enabled progress but did not produce a validated contract.

Across the five baseline, eight setup, and two diagnostic sessions, total measured agent time was **6,524.689 seconds (1h 48m 45s)**, with **4,348,902 observed total tokens** and **478,566 uncached input + output tokens**. Ten interrupted requests lack usage, making these token totals lower bounds. These totals exclude parent research, preparation, inspection, and independent grading.

## Runner setup failures and exclusions

Eight started setup/preflight sessions consumed **2,027.811 seconds (33m 48s)**, **1,831,429 observed tokens**, and **184,901 uncached input + output tokens**. Five interrupted requests lack usage, so token totals are lower bounds. These costs are preserved separately, not erased from the experiment or charged to the valid five-case baseline. Prepared but never started reservations are identified as such in [summary.json](summary.json).

- `q1-c01`: OMP compatibility settings omitted `reasoning_effort`; corrected and wire-verified before the baseline.
- `q2-c01`, `q2-c02`: nested macOS sandbox execution prevented initialization; interrupted during runner repair.
- `q3-c01`, `q3-c02`: model-visible rewritten shell history encouraged copied sandbox wrappers; background shell execution also created polling loops. These have mixed model/runner causes. The corrected runner keeps commands foreground and restores original arguments in model-visible history. C02 also listed outside Cargo-cache filenames, a protocol deviation; no dependency source content was observed.
- `q5-c02`: the initializer exception failed inside a compound `cd && ... init` shell command, leaving a partial project. A restricted trusted initializer broker fixed this before retained `q6-c02`.
- `setup-smoke`, `setup-smoke-broker`: mechanical runner checks, not contract tasks.

Some contaminated setup attempts happened to produce valid code. They remain excluded for documented protocol reasons. Conversely, the valid-protocol C03–C05 failures are retained. See each record's `metadata.json`, API streams, command logs, and access audit rather than interpreting run labels as immutable runner versions.

## Comparison with Luna High

| Final measured cohort | Complete sessions | Validated contracts | Summed agent time | Observed total tokens | Uncached input + output |
|---|---:|---:|---:|---:|---:|
| Luna High, five final workflow runs | 5/5 | 5/5; 81/81 policy checks | 993.289s (16m 33s) | 5,299,404 | 341,964 |
| Splash Qwen low, frozen-skill baseline | 1/5 | 2/5; 12 checks on delivered contracts | 2,695.834s (44m 55s) | 1,663,096* | 181,432* |

The Luna row uses final selected runs after its development/refinement study; Qwen uses one valid baseline run per case. Model, tokenizer, hardware, runner, system prompt, tool interfaces, and cache behavior differ. Qwen's explicit per-completion output cap was not matched to a verified equivalent desktop Luna cap; planning truncation is therefore a model/runner/budget interaction, not evidence of an intrinsic inability to code. Both studies use these same development cases, not an unseen holdout. The table measures practical outcomes, not a controlled causal effect of model quality, skill changes, speed, or cost. Qwen used fewer observed tokens while accomplishing less and taking longer; that does not establish better efficiency.

## Information access, scope, and reproduction

Model sessions receive only the contract request, local frozen skill, their own workspace, the pre-provisioned toolchain, and normal runner tool/system instructions. Other skills, rules, extensions, web tools, delegation, prior answers, reference implementations, and the hidden grader are disabled or withheld. The policy adapter guards native file tools and wraps shell execution. Only trusted `simplex init NAME` receives the initializer's package-version metadata network exception; builds and tests use offline Cargo. Skill and toolbox hashes are checked after each run.

Observed retained calls show no web research, outside reference/answer access, or dependency-source inspection. Some sessions also inspected their provided workspace-local launcher/sandbox profiles; these contain tool configuration, not contract teaching or solutions. C03's `/tmp` move contains its own authored code and is disclosed above. [access-review.json](access-review.json) records observed native paths and tool surfaces. Enforcement is a scoped adapter plus shell sandbox, not a universal proof against every information channel. The reused Splash server/prefix cache was not reset; per-request usage is read from API streams, not cumulative server counters. Hardware and loaded model identity are pinned in [environment-status.json](environment-status.json).

The independent grader's C04 checks cover lower-bound transaction locks, not current-chain expiry or live consensus inclusion. C05 checks version, current-input sequence, disable/time flags, and relative-delay thresholds, not observed UTXO age. No deployment or broadcast is part of this benchmark. Those limitations also apply to the Luna comparison.

See [README.md](README.md) for commands and [results.csv](results.csv) / [summary.json](summary.json) for machine-readable results. Each run preserves the delivered prompt, copied skill hashes, configuration, API request/response streams, OMP transcript, unchanged project when present, command log, metrics, grading adapter/vectors, and execution results. Runner scripts are versioned under [scripts](../../scripts/).
