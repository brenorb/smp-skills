# Simplicity skill regression benchmark

A **28-task development/regression suite across 22 source families**, ready for expert review. It uses the corrected C01–C24 requests from the BLOCKSTREAM root as the current working corpus. C23 becomes seven distinct predicate tasks; C10 and C11 are preserved but excluded from scoring because no practical positive witness is known. [Coverage and limitations](coverage.md) lists every source case.

The tasks were reported as skill-optimization material. Historical exposure to this exact corrected version is unverified. Treat the results as regression evidence; use a separately authored, frozen holdout to evaluate generalization.

## Run

Python 3 standard library only. From the repository root:

```sh
python3 benchmarks/skill-optimization-regression/build_corpus.py --check
python3 benchmarks/skill-optimization-regression/score.py validate
python3 benchmarks/skill-optimization-regression/score.py provision C01 /tmp/simplicity-c01-worker
python3 benchmarks/skill-optimization-regression/score.py init-results /tmp/simplicity-review.jsonl
python3 benchmarks/skill-optimization-regression/score.py report /tmp/simplicity-review.jsonl
```

For lightweight scorer/schema checks, run `python3 -m unittest discover -s benchmarks/skill-optimization-regression/tests`.

`provision` creates a new worker directory containing only `prompt.md`. Supply the selected skill snapshot and pinned tooling to the worker separately, in a fresh environment with fixed model settings and limits. Ask it to produce actual project files and record tool/build logs. Do not give it access to this suite's private files, implementation index, audits, or answer keys. The CLI copies prompts; it does not enforce workspace isolation or launch agents.

A qualified reviewer then inspects the implementation against `private/oracles.json`, fills each binary observation and evidence pointer in the review JSONL, and supplies their reviewer identity. Unknown judgments remain `null` with status `incomplete`. See [rubric.md](rubric.md). Save raw worker artifacts, original logs, review records, and completed `run-metadata.template.json` per run. Output commands refuse to overwrite existing files.

## Scoring and evidence

Every bundled check is an **expert policy-review criterion**, derived from exact source clauses and a pinned implementation review. There are no bundled executable contract oracles. A positive observation means the reviewer found that the implementation satisfies the clause; it does not mean a spend was executed.

The report includes every task, missing/incomplete/excluded records, task review pass rate, source-family review pass rate, compilation evidence, and failure categories. Source-family aggregation requires all seven C23 tasks to pass before C23 passes, avoiding sevenfold weighting in that comparison. `compile_correctness` counts matches to `compile_expected` only where a boolean compilation observation and log pointer are supplied. Unknown compilation is omitted from that metric and cannot earn a build-verified pass. No behavioral execution score is inferred.

`results/unscored.jsonl` and `results/coverage-report.json` demonstrate the reporting format with all tasks unreviewed. They contain **no measured model results**. No fresh model evaluation or contract execution was performed while packaging this suite.

## Files and reproducibility

- `prompts/` contains model-visible tasks. Non-C23 tasks combine the exact original shared prefix and case section. C23 prompts explicitly narrow the task to one predicate and retain shared architecture context.
- `private/sources/` preserves the complete request bytes, pinned implementation index, and archived 24-case source-review record. `private/oracles.json` contains clause-level rubrics and evidence references.
- `manifest.json` records source IDs, prompt/section hashes, derivations, limitations, exclusions, and private-oracle hashes. `build_corpus.py` deterministically reconstructs generated files from frozen snapshots; `--check` compares bytes without writing.
- [Source discovery](source-discovery.md) and its JSON inventory record the root/archive version mapping and hashes. Historical runs used earlier prompts and must not be treated as runs on the corrected corpus.

For a fair skill comparison, freeze prompts, rubrics, model/reasoning settings, toolchain, limits, and skill hashes before either run; use fresh sessions and blinded expert review where feasible. Expert judgments are not a formal equivalence proof. Add independently validated executable vectors before making claims about runtime correctness or full protocol behavior.
