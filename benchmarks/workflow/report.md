# Measured workflow results — 2026-10-01 (America/Sao_Paulo)

All five latest attempts completed actual `simplex init`, contract authoring, `simplex build`, generated metadata inspection, `cargo check --offline`, and meaningful `simplex test --no-simplex --show-output` suites. Every final source passed independent grading unchanged. C04 is a qualified pass for the disclosed lower-bound timeout design; no live-chain inclusion was tested.

| Case / retained attempt | Time | Total tokens, cached included | Uncached input + output | Own Rust test groups | Independent policy checks | Skill commit |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| C01 / w2-c01 | 137.186 s | 983,399 | 45,159 | 4 | 5 pass | d7a1317 |
| C02 / w3-c02 | 212.692 s | 1,378,158 | 131,182 | 5 | 7 pass | 56fa636 |
| C03 / w2-c03 | 162.460 s | 980,889 | 48,793 | 3 | 13 pass | 56fa636 |
| C04 / w2-c04 | 231.662 s | 656,723 | 61,779 | 7 | 14 pass | 56fa636 |
| C05 / w2-c05 | 249.289 s | 1,300,235 | 55,051 | 5 | 42 pass | 56fa636 |

Latest five: **993.289 seconds summed Luna time**, **5,299,404 total tokens**, **341,964 uncached input plus output**, **81/81 independent policy checks**. Loop-based tests execute multiple cases per Rust test group.

Entire workflow study: **11 fresh chats**, **3128.521 seconds summed Luna time**, **12,014,345 total tokens**, **677,641 uncached input plus output**, **169 independently graded policy checks**, all pass. The output-only pilot is excluded.

The initial five successful workflows took 1951.114 seconds summed, with 280,443 uncached input plus output. Final selected attempts were faster, but their uncached token accounting was higher; do not claim a cost reduction. Cached input is already inside the total, and reasoning tokens are already inside output. Model/server cache behavior, app context, source reads, and tool turns affect these measurements. No pricing estimate is provided.

The initial cohort ran concurrently; retries were sequential to remove cold-build contention. Each project still started with a fresh target. This is a confounded speed comparison, not a controlled causal estimate. The hash consistency rule changed during the retries; C01 uses the preceding skill snapshot while C02–C05 use the final revision. The added rule concerns public-key-hash test data, which C01 does not use.

## Observed mistakes and revisions

**Attribution correction:** These observations motivated changes, but do not establish that the skill caused each mistake. The hash assumption and lost command handles are primarily agent execution/verification failures; module setup is mixed, and fixture-directory setup is a plausible missing recipe prerequisite. Some added instructions are compensating guardrails rather than domain corrections. See the [failure attribution audit](failure-attribution.md) for trace evidence and the gate for future edits.

- Initial C01 duplicated the initializer’s module declaration, encountered E0428, and repaired it itself. The skill now requires scaffold inspection and one declaration.
- Initial C03/C04 attempted to copy a fixture before creating its directory. The skill now specifies mkdir before copy.
- All initial chats duplicated running commands or overlapped Cargo check/test, waiting on build locks. Revised instructions preserve session IDs and serialize compilation. No repeated concurrently running Cargo invocation appears in the retries.
- C02 guessed the supplied hash differed from fixture key 1, causing a wrong negative expectation. A generic key-hash helper and reference warning were insufficient: the second chat repeated the mistake and fixed it from a real failing test. The third skill revision requires comparing fixture data before classifying a negative case. The third fresh C02 chat established the exact match and passed its first full test suite.
- Small self-recovered tool errors remain (wrapper help usage, a relative launcher path, and patch formatting/matching). They are preserved rather than represented as flawless first-pass work. In C05, the final dependency pin prompted another build/check/test run.

## Independent reference comparison

C01–C04 match the frozen upstream examples under equivalent keys and witness encodings. C02’s upstream hash is an immutable literal, while Luna deploys with the supplied value. C05 intentionally differs: the reference’s deprecated transaction-wide relative-lock jet accepts another input’s delay; Luna’s current-input sequence check rejects it. See [reference evidence](../reference-comparison/README.md).

C04 cannot read current chain height or automatically expire cooperation. Its sender refund uses effective transaction lock height 1000. These vectors validate that predicate, not exact blockchain availability at height 1000. C05 checks current-input sequence/version/flags, not observed live UTXO age.

## Isolation and reproducibility

All contexts verify Luna High, all delivered prompts match their snapshots, all skill/tool hashes and copied fixtures are unchanged, all intended sources appear in build metadata, and token totals agree with the desktop database. Full visible call traces contain only file edits, shell execution, and waiting on shell sessions. No outside information access was observed. A few own-workspace setup/read commands bypassed the launcher; per-attempt audits disclose them. The only enabled external-network exception is trusted Simplex init’s package-version metadata request.

No reference solution, hidden grader, previous answer, or parent repair was given to Luna. This is an instruction-constrained desktop evaluation with sandboxed CLI commands, not proof that every possible outside tool was technically unavailable. The same five cases drove refinement, so they are development benchmarks rather than a holdout.

Raw records: [all-attempt CSV](results.csv), [machine-readable summary](summary.json), and each run directory. Skill versions are tagged `skill-workflow-v1`, `skill-workflow-v2`, and `skill-workflow-v3`. The repository-local skill remains uninstalled.
