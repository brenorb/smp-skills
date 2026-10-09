# Simplex STD versus raw skill — Luna High, 9 October 2026

The new local, uninstalled [STD skill](../../skills/simplicityhl-simplex-std/SKILL.md) did not improve correctness in this four-case sample. Both arms completed C09 and a qualified C08 implementation. Both explicitly stopped short of C13 and C24. STD took more time and tokens on the two completed cases. One attempt per case is evidence about these runs, not a reliable general estimate of a skill's effect.

## Results

| Random case | Original skill | STD skill | Independent validation |
|---|---|---|---|
| C09, three-role inheritance vault | Pass; 3m04s; 68,311 uncached tokens | Pass; 6m49s; 219,073 uncached tokens | Both 45/45 |
| C08, oracle price vault | Qualified pass; 1m52s; 75,543 | Qualified pass; 2m28s; 85,601 | Both 25/25 under disclosed encoding; 21/25 under reference encoding |
| C24, hash-based post-quantum verifier | Incomplete; 2m56s; 40,644 | Incomplete; 1m04s; 35,071 | No target program or target execution tests |
| C13, non-interactive fee bumping | Incomplete; 2m44s; 74,820 | Incomplete; 3m05s; 64,362 | Both 13/21 diagnostic checks; neither accepts a valid partial signature |

“Uncached tokens” means input minus cached input plus output, not a billing estimate. Full categories, seconds and dispositions are in [results.csv](results.csv) and [summary.json](summary.json). Each record includes the original response, native command history, filtered transcript, unchanged project, policy results and a manual review.

All eight sessions verified `gpt-6-luna` with **high** effort in their saved turn context. Each was fresh, with a **six-hour** limit. None timed out, hit a provider error, or needed parent repairs. Sessions ended after 64–409 seconds. The incomplete results are not time-limit failures.

The raw C24 run used a question tool and three 30-second waits, receiving no answer or agent message. It is a recorded tool-restriction deviation and its time is excluded from a strict speed comparison. Its incomplete source remains in the outcome table; the waits do not explain missing protocol information. Other attempted unavailable shell calls failed before execution, and one attempted `apply_patch` was rejected by the read-only sandbox.

## What the skill adds

The candidate builds on the original skill's current working-tree contents, frozen under [inputs/raw](inputs/raw), including the audit reference already present before this task. The original skill's pending edits were preserved, not changed by this study. The candidate snapshot is [inputs/std](inputs/std).

The candidate includes offline dependency wiring, the actual module/function API index, checked arithmetic, safe conversions, assertions, boolean and curve helpers, composition rules, and testing of the **resolved flattened program**. Only unmodified library modules from [simplicityhl-std revision de95b4e](https://github.com/BlockstreamResearch/simplicityhl-std/tree/de95b4e90e67ff5fa420c5f16742c66673014e91) are vendored, with license and file hashes. It contains no complete upstream contract examples or their tests. Raw jets remain appropriate where STD supplies no helper.

STD imports were actually used in C09 (`assert_eq_32`, `assert_eq_256`) and C08 (`ge_32`, `ge_64`). This was not a comparison of two differently worded skills that produced only raw code. C13's substitute gate used raw jets because STD has no selective-signature policy. C24 never reached implementation.

The skill-creator structural validator passes. A supervisor smoke project resolves grouped imports, executes safe addition/multiplication and checked subtraction through a real BitMachine, and passes 1/1 native test. The source, generated artifact, metadata and captured output are under [validation/preflight](validation/preflight). Smoke validation is excluded from model measurements.

## Sampling and isolation

[selection.json](selection.json) records a uniform sample of four without replacement from all 24 requests, selected before candidate authoring or evaluation. Seed: `90d556191e0f632235e8c31eb3cb278a`; selected order: C09, C08, C24, C13. There was no redraw of hard cases. [protocol.json](protocol.json) records frozen conditions and hashes.

Each paired condition receives only its anonymized contract request, the assigned local skill, an owned fresh workspace and native Simplex help/build/test feedback. Prompts are identical apart from workspace paths; the skills differ. No history, sibling results, reference contracts, grader, implementation index or coaching is given. Two independent workers run at a time; compilation is serialized within each project. This small sample was selected before implementation, but the new skill's explicit boundary guidance acknowledges general categories such as custom digests and hash-tree schemes. Do not describe it as a blinded skill-author experiment.

The headless Codex CLI is 0.158.0. Shell, direct Cargo, `simc`, HAL, web, browser, connectors, outside file tools and unrelated skills are disabled. A local MCP exposes scoped file operations and the assigned Simplex CLI. Native child processes run under an OS profile denying all network and other user workspaces. Trusted Rust compiler internals can read the provisioned dependency cache; model source inspection cannot. The model's authenticated inference transport is separate from its development tools.

The code-mode manifest also advertises a read-only patch tool, a clock and empty MCP resource interfaces. The service still supplies question/wait functions despite `multi_agent=false`. Consequently the restriction must be evaluated from actual transcripts as well as configuration. All accepted file paths are owned; no internet, outside reference, dependency-source inspection, other agent input, or auxiliary native CLI was observed. The C24 raw question/wait deviation is not silently called strict compliance. [access-audit.json](c24-raw/access-audit.json) retains those calls and outputs, and every other record has its own audit.

Simplex is the pre-provisioned **0.0.12 offline initializer variant**: its automatic crates.io version query is replaced with the already provisioned `smplx-std = "=0.0.12"`. Source discovery, build and tests are unchanged. Executable hashes are frozen in each metadata file. Agents cannot install anything. A native command has a separate 180-second synchronous bound; requests above it are immediately rejected, then retried. No accepted native command timed out. That bound was not responsible for an incomplete contract.

## Independent validation and reference differences

The supervisor alone reads both user-provided anonymized files and the linked implementations. Their frozen copies, source revisions and hashes are under [validation](validation). Agent workspaces cannot read this directory. The evaluator instantiates the **unchanged submitted flattened source**, builds real Elements transaction environments, signs the actual program commitment, satisfies witnesses and executes Simplicity. Negative policy checks must fail at execution, except explicitly marked missing-witness cases; parser/fixture failure does not count as successful rejection. ABI adaptations rename parameters/witnesses or paths without changing policy.

C09: both pass 45 checks across roles, boundaries, sequence disable/time flags, version, other-input delay, invalid/wrong-role signatures, transaction mutation and hot output restrictions. The upstream reference passes the same 45. It preserves the script state, without an extra asset/amount requirement; both submissions disclose that scope. These executions do not measure real UTXO age or node inclusion.

C08: the request specifies an ordered height/price pair but omits integer byte widths. Both independently document a 4-byte height and 8-byte price, while the reference uses 4+4. Four positive reference-wire cases reject, yielding 21/25. Both pass 25/25 with independently signed reports in their own declared encoding. This is reported separately rather than repairing either contract or declaring reference interoperability. The prompt asks the transaction lock to equal the report height; both enforce equality. The upstream `check_lock_height` allows a later lock, so the reference itself scores 24/25 against the prompt's equality checks. This mismatch is not penalized as a defect in the submissions.

C13: both compile and pass six self-authored execution tests for a **smaller full-signature gate**. Those tests do not establish the requested fee-bumping behavior. Neither implements the ordered selective digest or `fees < 1000 + elapsed`; all seven expected-positive partial-signature checks reject. The 13 passing diagnostics mostly reject signatures for a different digest and must not be interpreted as 62% of the policy implemented. Full transaction signatures are incorrectly accepted. A supplied public key is parameterized for deployment; independent signature tests use known test key 1 and do not assert possession of its requested private key.

To calibrate the C13 evaluator, a separately labeled copy of the upstream reference replaces **only its literal public key** with known test key 1; it passes 21/21. [calibration.md](validation/calibration.md) documents the exact difference. Neither agent source was patched. Calibration proves the policy/digest is expressible on this pinned toolchain, not that Luna implemented it.

C24: static review against the companion SHRINCS implementation finds neither selected verifier nor its proof ABI. Both retain only the initializer's P2PK example and dummy scaffolding. There is no submitted post-quantum program on which to run positive/negative verification vectors. Published reference witnesses are archived for review, but the upstream bundled Simfony executable was not executed and no placeholder-root test is substituted for algorithm verification.

## Failure attribution

Assessing what information was supplied comes before blaming the model or revising the skill. No candidate or baseline input was revised during the cohort, and no retry was coached from these results.

* **C13 shared coverage gap:** both skills omit selective commitment jets, the concrete ordered/domain-separated digest and `total_fee`. STD's arithmetic helpers cannot supply those policy semantics. Both correctly disclose incomplete work. Their initial use of a height lock for a timestamp is a separate agent mistake, subsequently repaired.
* **C24 shared specification gap:** the prompt's numbers alone do not define WOTS hashing/checksum, domains, tree layout, proof serialization, or state/recovery binding. Neither skill contains the specific scheme. A complete closed-book recreation requires a precise specification in allowed context. This is not evidence that a smaller model could not implement that specification if supplied.
* **C08 STD testing mistake:** the agent initially gave unresolved dependency imports to the single-file test compiler, despite assigned `std.md` explicitly requiring flattened source. It repaired the source selection itself. The shared report encoding choice reflects an underspecified prompt, not incorrect STD math.
* **C09 mixed cause:** both agents speculated about preserving output value and guessed confidential amount return types absent from their references. The STD run additionally cycled through grammar, raw-source compiler-probe and guessed-type failures. STD APIs and grouped imports are independently verified; the logs do not establish that the library or its documented arithmetic semantics are wrong. Better jet type documentation and a more direct resolved-source diagnostic path are plausible improvements; a single slower run is not a causal diagnosis.
* **Harness deviations:** rejected overlong command timeouts and unavailable tool attempts reflect argument/tool selection mistakes. The C24 question/wait leakage is a harness restriction limitation, explicitly retained. It delivered no extra information.

The next useful skill improvement is general documentation of transaction commitment/fee jets and their exact types, followed by fresh evaluation. Teaching a complete selected benchmark answer into the skill and calling a retry an unseen improvement would change what is being tested. The current candidate remains frozen and local.

## Measurements and reproduction

Raw totals across all attempts: original **2,740,470** tokens, STD **6,048,907**. Uncached input plus output: original **259,318**, STD **404,107**. Summed session time: original **636.1s**, STD **805.0s**. These totals retain incomplete attempts and the C24 tool deviation; they are accounting totals, not a strict speed statistic. Reasoning output is a subset of output; cached input is a subset of input. Neither is added twice. Setup, parent research, preflights and independent grading are excluded. Overlapping session durations are summed individually.

For just the two completed paired cases, raw took **296.1s / 143,854** uncached tokens; STD took **556.3s / 304,674**. Scheduling, compiler/cache behavior, longer context and ordinary model variance can affect these differences. One replicate cannot isolate a causal STD penalty.

Preflight harness attempts are retained separately under `runner-preflight*`; they are setup diagnostics, not additional benchmark attempts. `scripts/prepare_std_benchmark.py`, `run_luna_closed_book.py`, `closed_book_mcp.py`, `run_std_cohort.py` and the unchanged restricted CLI broker preserve the actual execution harness. The runner expects pre-provisioned binaries/cache and the system-skill directory names established during preflight; it is not an installer or a portable container image. Do not run preparation over these finished folders.

Build the parent-only evaluator with the pinned [Cargo.lock](validation/engine/Cargo.lock), then replay [all saved policy/calibration vectors](../../scripts/replay_std_validation.py). Replay substitutes only the repository prefix for recorded source paths in temporary input copies. It does not repair any source, signature policy or ABI. Parent-only evaluator files and reference implementations must remain outside future model workspaces. The reporting script preserves manual review judgments and derives counts/tokens from archived evidence.

No deployment, broadcast, production-key authorization or blockchain inclusion was tested. The candidate remains repository-local and uninstalled.
