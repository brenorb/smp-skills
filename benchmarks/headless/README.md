# Headless local Qwen comparison

The requested model is `incoai/Qwen3.8-27B-Splash`, served by the existing local Splash instance. OhMyPi 18.2.9 runs five separate, headless sessions with **low reasoning**, the Luna-final repository-local SimplicityHL skill frozen at `skill-workflow-v3` / `56fa636`, and the same C01–C05 requests and independent grader used for Luna High. The skill is not installed. See [report.md](report.md) for results, attribution, diagnostics, and setup costs.

## Protocol

- Fresh workspace, session storage, and configuration per case; sequential execution; 600-second agent limit, a 630-second external backstop, and an 8,192-token maximum per model completion.
- Only the case request and frozen skill supply contract information. Own files, generated scaffolding, local CLI help, and compiler/test output are permitted. No other skills, rules, extensions, web tools, delegation, prior answers, reference implementations, or hidden grader are supplied.
- Local coding tools are `read`, `bash`, `edit`, `write`, `grep`, and `glob`. The runner adds a workspace access gate. Shell commands use the same toolchain/cache and macOS sandbox as the Luna runs, with a trusted initializer-only package-version network exception. The runner adapter avoids nested sandbox execution. A restricted parent broker runs only the trusted initializer inside this workspace, so the metadata exception works within compound shell commands. Rewritten sandbox commands are restored to their original form before model-visible history is forwarded. Background shell execution is disabled for the retained comparison.
- The API proxy preserves actual request/response streams and checks `reasoning_effort: low`. The installed Splash frontend passes this value into its chat template. The model's own reasoning/output lengths remain model-selected.
- Agent projects are copied unchanged, including authored tests and generated bindings. The supervisor supplies only a witness/parameter ABI adapter to the independent grader after the session ends. It never repairs agent code or gives hints.

The five retained runs are `q5-c01`, `q6-c02`, and `q5-c03`–`q5-c05`. Prepared reservations that were never started are not model attempts. Setup attempts are kept with explicit exclusion reasons; their cost is reported separately. Exclusions address runner/configuration failures, not poor contract results. `q7-c03` is a fresh v4 skill diagnostic with the original limits; `q8-c05` uses the original v3 skill with a 1,200-second agent limit and 16,384 tokens per completion. Both are separately reported diagnostics, never replacements for baseline failures.

## Accounting and limits

`metrics.json` sums Splash's per-request `usage` values rather than lifetime server counters. Prompt totals include cached input; reasoning is a subset of completion tokens. Uncached input plus output subtracts cached input exactly once. Missing usage on an interrupted request is disclosed; such token totals are lower bounds.

Time measures OMP process startup through completion/termination, including inference, tools, compilation, and tests. The existing server and prefix cache are reused, while each project has a fresh Cargo target. Model, serving hardware, runner, system prompt, and tool interfaces differ from the desktop Luna benchmark. This is a practical end-to-end comparison, not a controlled causal estimate of model quality, speed, or skill effectiveness. One attempt per retained case does not measure a success probability.

C04 remains a qualified implementation because SimplicityHL cannot inspect current chain height or enforce an upper expiry. Offline vectors check transaction lower-bound locks rather than live-chain inclusion. C05 vectors check current-input sequence/version/flags, not observed UTXO age.

## Reproduction

Use `scripts/prepare_workflow.py CASE RUN --record-dir benchmarks/headless --workspace-prefix qwen-simplex --model incoai/Qwen3.8-27B-Splash --reasoning low`, followed by `scripts/run_headless.py RUN` and `scripts/collect_headless.py RUN`. To reproduce the frozen baseline after skill updates, pass `--skill-dir benchmarks/headless/q5-c01/skill --skill-commit 56fa636` during preparation. The local OMP executable and Splash endpoint are prerequisites; no global configuration is modified. Record the run's ABI in `adapter.json`, then run `scripts/grade_run.py RUN --record-dir benchmarks/headless --source simf/ENTRYPOINT.simf`. If no source was delivered, record that fact rather than calling the grader on invented code. `scripts/report_headless.py` summarizes the retained cohort and all setup/diagnostic records; its retained run list must be updated for a separate replication.

Full transcripts, API streams, commands, prompts, copied skill snapshots, projects, independent vectors, and metrics remain in each run directory. Access enforcement is a scoped tool adapter plus sandboxed shell execution, not a universal proof against every possible information channel. Audit observed calls before claiming closed-book behavior.
