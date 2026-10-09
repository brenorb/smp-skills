# SimplicityHL: local skills and agent benchmarks

The repository-local skill is [skills/simplicityhl-simplex/SKILL.md](skills/simplicityhl-simplex/SKILL.md). It is **not installed**. This private repository is [brenorb/smp-skills](https://github.com/brenorb/smp-skills).

The new local [Simplex STD skill](skills/simplicityhl-simplex-std/SKILL.md) bundles the pinned SimplicityHL standard library and stays uninstalled. The [random four-case Luna High comparison](benchmarks/std-vs-raw-2026-10-09/report.md) uses fresh restricted headless sessions, actual CLI/build/test execution and independent unchanged-source validation. Both skills completed C09 and a qualified C08 under their declared report encoding; both left C13/C24 incomplete. The STD arm showed no correctness improvement in this sample and cost more on the completed cases. The report separates reference compatibility, missing context, model mistakes and a recorded C24 question/wait tool deviation.

The local [simc/HAL skill](skills/simplicityhl-simc-hal/SKILL.md) is also uninstalled. The [C05 comparison report](benchmarks/c05-toolsets/report.md) tests both skill packages and a matched no-skill control for each, using OhMyPi Splash Qwen low with restricted native CLIs and no child network access. Only the simc/HAL-skilled source passes all 42 independent checks; all four sessions reach the deadline without completing their own validation workflow. The [protocol](benchmarks/c05-toolsets/README.md) records actual execution and unchanged-source grading separately from compilation exits. [Simplex diagnostics](benchmarks/c05-toolsets/simplex-diagnostics.md) explains the source-discovery bug and the permitted compiler-probe workaround.

The [six-hour C05 repetition](benchmarks/c05-toolsets-6h/README.md) is running with identical skill/binary hashes and tool restrictions. The discovery bug was reproduced on the unmodified original CLI and reported upstream as [smplx issue #175](https://github.com/BlockstreamResearch/smplx/issues/175); [local reproduction records](benchmarks/upstream-issues/source-discovery/) preserve the evidence.

The additional [headless Splash Qwen low report](benchmarks/headless/report.md) evaluates the same first five requests through OhMyPi using `incoai/Qwen3.8-27B-Splash`, fresh sessions, actual CLI/test execution, a frozen skill, and independent grading. It distinguishes full session completion from a correct contract, records failed runs and setup overhead, and keeps skill and resource-budget diagnostics outside the baseline score. The [headless protocol](benchmarks/headless/README.md) explains reproduction and access restrictions.

This evaluation requires Luna to perform the engineering work: initialize a Simplex project, write a contract and executable tests, compile, check generated Rust bindings, run tests, and repair its own mistakes. The earlier output-only trials are preserved as a **superseded pilot**, excluded from workflow success claims and measurements. See [pilot-report.md](benchmarks/pilot-report.md).

## Actual workflow results

Every workflow attempt uses a fresh Codex desktop chat with **gpt-6-luna / high**, verified against its saved turn context. The final result for each case is independently graded without modifying Luna's contract. Full timings and token categories are in [results.csv](benchmarks/workflow/results.csv), [results.md](benchmarks/workflow/results.md), and [summary.json](benchmarks/workflow/summary.json). The final measured results and qualifications are in [the workflow report](benchmarks/workflow/report.md).

A passing project must have actual successful `simplex init`, `simplex build`, `cargo check --offline`, and `simplex test --no-simplex --show-output` invocations. It must generate metadata for the intended source and pass its own nonempty execution tests. The parent then runs independent policy vectors against the unchanged source. These are real Simplicity `BitMachine` executions with an Elements transaction environment, actual Schnorr signatures, instantiated commitments, and witness satisfaction. Missing/malformed witnesses can reject before execution; the count is therefore described as policy checks rather than asserting every vector reaches execution.

## Inputs and restrictions

Luna receives one frozen C01–C05 request, the local skill, a fresh workspace, and pre-provisioned Simplex/Rust tools. No hidden grader, reference contract, earlier attempt, sibling chat, parent hints, or internet documentation is supplied. The generic fixture bundles transaction construction, signing, and evaluation, but no contract policy or expected test results. Luna writes its own `.simf` code and behavior tests. Its ordinary desktop system instructions/tool descriptions and skill catalog remain inherited; the supplied prompt prohibits loading other skills, browsing, delegation, dependency-source inspection, and outside files.

Shell commands use `toolbox/run`, which applies a macOS sandbox denying content reads of other user workspaces and external network use. Compiler access to a pre-provisioned Cargo source cache is allowed, but agent inspection of dependency source is forbidden. Loopback access supports local development. The trusted `simplex init NAME` binary alone receives a network exception for its automatic crates.io package-version request. This is disclosed package initialization, not a research allowance.

The launcher is **not an agent-wide security boundary**: normal file-edit tools and an unsandboxed shell tool still exist. Actual transcripts are reviewed for information-access compliance. C03 and C05 in the initial workflow cohort made some unsandboxed reads of their own skill/project; the third C02 attempt also issued a local fixture-directory/copy setup without the wrapper; those launcher deviations are recorded, and no outside information access was observed. Do not equate the launcher with technically removing every prohibited tool. Skill snapshots and executable hashes are checked after each run.

The desktop app creates a suffixed initial directory because the provisioned workspace already exists. The prompt routes work to the provisioned workspace; both paths are recorded. The decoded delivered prompt is checked against its saved snapshot.

## Refinement and timing

[The failure attribution audit](benchmarks/workflow/failure-attribution.md) distinguishes skill defects from agent mistakes, mixed causes, and environment issues. A passing retry does not prove the skill caused the earlier failure or that an added instruction fixed it. [Initial workflow findings](benchmarks/workflow/w1-analysis.json) record the mistakes that motivated revisions: a duplicate generated Rust module, a missing fixture directory, borrowed Rust helper lifetimes, a false assumption about a supplied public-key hash, and duplicate/concurrent Cargo commands that waited on build locks. The skill now teaches scaffold inspection, fixture setup, preserving running command IDs, serializing compilation, and explicit fixture-hash consistency before classifying negative tests. The C02 hash mistake repeated after its first wording change, triggering a stronger instruction and another fresh chat.

The first workflow cohort ran five chats concurrently with cold project targets. Later attempts run sequentially, still with fresh source/targets and the same offline dependency cache. This removes cross-project Rust build contention. `rg` was also added to the provisioned tool PATH. Timing changes combine skill changes, scheduling, ordinary model variance, and compiler/cache effects; this is not a controlled estimate of the skill's causal speedup. Operational bounds are 600 seconds per attempt and at most three workflow attempts per case. These same five development benchmarks drove skill refinement; they are not an unseen holdout. This is a small empirical check, not proof of general reliability. Every attempt records its own skill commit; the hash-consistency change happened during the sequential retries, so the `w2` label does not imply a single immutable skill version.

## Reference comparison and consensus limits

The supervisor reads the user-provided implementation index and freezes the first five upstream examples with exact revision, URLs, hashes, licenses, ABI adaptations, and results under [reference-comparison](benchmarks/reference-comparison/). These files are never copied into Luna's workspace.

C01–C04 match the upstream policy checks under equivalent deployment keys and witness encodings. The upstream C02 hash is a literal; Luna can supply the same value as a deployment parameter. Upstream C03–C05 use example keys while Luna parameterizes those roles. Byte-for-byte source/CMR equality is not required.

C04 remains a **qualified pass**: neither the reference nor Luna can read current chain height or automatically switch off cooperation at a deadline. The disclosed implementation keeps the cooperative path available and adds a sender refund with the transaction lower-bound lock at height 1000. A passing predicate is not proof of exact node inclusion at current height 1000; consensus finality boundaries were not exercised on a node.

The frozen upstream C05 uses `broken_do_not_use_check_lock_distance` and **accepts** the independently tested case where another input has sequence 1000 while the current input has sequence 0. Luna's current-input sequence parsing rejects it, matching the requested UTXO-relative restriction. The comparison reports this upstream discrepancy rather than penalizing the corrected behavior. C05's execution checks cover version, disable/time flags, below/at/above threshold, and other-input delay. They do not observe real UTXO age on a blockchain.

No deployment, broadcast, regtest inclusion, or production-key claim is made. Offline transaction execution and binding compilation are the scope of this benchmark. The fixture's synthetic outputs do not cover arbitrary covenants or funded transaction construction.

## Measurement and evidence

Token accounting comes from each chat's actual `token_count.info.total_token_usage`, cross-checked with the desktop thread database. It includes ordinary app/system context, repeated input across tool turns, cached input, and output. **Cached input is a subset of input; reasoning output is a subset of output.** Neither is added again. Reports show raw totals and uncached input plus output separately; the latter is not a currency/billing estimate. These measurements are for Luna, not the parent evaluator, and are not skill-only prompt lengths.

Time is actual `task_complete.duration_ms`, including Luna's tool waits and compiler work. Summed turn time counts overlapping chats independently. Preparation, source research, supervisor inspection, and hidden grading are outside the Luna measurements.

Each `benchmarks/workflow/<run>/` preserves the prompt, frozen skill, revision/hash manifest, decoded prompt confirmation, model/effort confirmation, token/time records, filtered visible transcript, original final response, launcher command log, unchanged final project, generated bindings/metadata, access audit, and independent grader adapter/vectors/results. Intermediate failures and Luna's repairs remain in the transcript. Encrypted reasoning, account-limit records, and unrelated chats are not exported.

## Reproduce

Tool versions and release hashes are pinned in [toolchain.json](benchmarks/toolchain.json). Binaries, upstream checkouts, dependency caches, and Rust targets are not committed. Provision the pinned Simplex 0.0.12 tools and Cargo dependencies before offline use.

```sh
cargo build --locked --offline --manifest-path benchmarks/grader/Cargo.toml
python3 scripts/grade_run.py w1-c01 --workflow
python3 scripts/grade_run.py w1-c04 --workflow --source simf/payment.simf
python3 scripts/compare_references.py
python3 scripts/report_workflow.py
```

`prepare_workflow.py CASE RUN` freezes a fresh skill/prompt and prepares an isolated toolbox. Create a fresh chat with the saved prompt, `gpt-6-luna`, and high reasoning effort; record its thread ID in metadata. `collect_workflow.py RUN` harvests that authorized chat and preserves its project without repairs. Adapt only ABI names/encodings for independent grading; `--source` supports different entrypoint filenames. Never supply the grader or reference directory to Luna. The skill was structurally validated with the skill-creator validator; workflow and policy checks provide behavioral evidence.

The [adversarial specification audit](benchmarks/spec-audit-2026-10-09/report.md) maps all 24 prompts to pinned references, records concrete differences and separates historical C24 compilation from verified recreation. It qualifies the earlier C24 causal explanation without changing frozen benchmark metrics or submissions.

The [prompt corrections](benchmarks/spec-corrections-2026-10-09/README.md) preserve the original inputs and the revised parent-directory requests and index. Revised requests target the pinned implementation predicates, including their quirks. Future workers need the shared conventions plus their selected case; historical scores still refer to their original frozen prompts.
