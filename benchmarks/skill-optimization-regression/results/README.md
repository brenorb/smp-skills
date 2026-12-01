# Evaluation runs

`unscored.jsonl` contains 28 blank expert-review records. `coverage-report.json` is its aggregation: all tasks are incomplete, compilation is unmeasured, and no model or behavioral result is claimed. These are format/coverage artifacts, not evaluated submissions.

Keep each raw per-task grader JSONL and its run metadata in a separate, immutable run folder. Do not overwrite prior runs; corrections should get a new run ID with a note linking the superseded record. Do not commit private prompts or answer keys to a public repository.
