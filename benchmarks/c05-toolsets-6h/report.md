# C05 six-hour comparison — interim results

The cohort is still running. Only the finished Simplex skill attempt has a valid comparison result so far. Skills, binaries, model, low reasoning, tool restrictions and per-completion output limit are unchanged from the [20-minute cohort](../c05-toolsets/report.md); only the per-session deadline was increased to six hours. No parent hints or source repairs were supplied.

| Condition | Status | Agent time | Reported total tokens | Uncached input + output | Independent policy checks | Own execution tests |
|---|---|---:|---:|---:|---:|---:|
| Simplex skill | Completed | 34m 53.3s | 2,054,243 | 131,011 | 42/42 | 24/24 |
| Simplex, no skill | Running | Pending | Pending | Pending | Pending | Pending |
| simc/HAL skill | Queued | Pending | Pending | Pending | Pending | Pending |
| simc/HAL, no skill replacement | Queued after primary cohort | Pending | Pending | Pending | Pending | Pending |

The finished attempt has complete usage for all 40 requests: 2,012,494 input tokens, including 1,923,232 cached tokens, and 41,749 output tokens, including 30,313 reasoning tokens. Cached tokens are a subset of input; reasoning tokens are a subset of output. The uncached-input-plus-output column is not a monetary cost estimate. Other attempts' missing usage, when present, makes their measured token totals lower bounds.

## Finished Simplex skill attempt

Qwen executed real `simplex init escrow`, `simplex build` and `simplex test --no-simplex --show-output --no-fail-fast`. Build metadata contains the authored `escrow.simf`, and the generated binding was compiled by the test invocation. Its 24 tests use the unmodified generic fixture, genuine signatures and actual predicate execution; negative policy cases require an execution failure rather than accepting a malformed witness. All 42 independent vectors then passed against the **unchanged** source. [review.json](c05-6h-simplex-skill/review.json), [execution.json](c05-6h-simplex-skill/execution.json) and [commands.jsonl](c05-6h-simplex-skill/commands.jsonl) record the inspection and execution evidence.

The timeline shows why extra time mattered for this fresh trajectory: initialization started at 4m 08.8s, build at 15m 59.0s, the first policy tests at 16m 26.9s, and the next run passed only 13/24 tests at 17m 43.1s. Qwen had written multi-argument `Left(a,b,c)` literals instead of a single tuple payload `Left((a,b,c))`. At 30m 05.4s it confirmed the tuple syntax with its own diagnostic probe. All 24 contract tests passed at 31m 46.2s, and the session finished at 34m 53.3s. A 20-minute stop on this trajectory would have interrupted the repair. This is a fresh run, so it cannot prove what the earlier generation would have done with more time.

The initial rejection helper also used `expect` where the fixture API requires `unwrap_err`, and one diagnostic test filter matched no tests. These were agent mistakes against correct documentation, repaired using local diagnostics. No skill change was made. The final test comment/report incorrectly calls `0xfffffffe` a 254-block delay: its disable bit is set and its low 16 bits are 65534. The implementation explicitly rejects the disable bit and is correct; the documentation error is preserved and disclosed.

Only assigned Simplex calls and owned-file operations were executed. An attempted private-toolbox read was blocked. Generated dependency path names were visible in a local `.d` file, but no dependency source contents were read. Authored tests contain no outside-file, network or process-spawning access. Both skills remain local and uninstalled.

## Excluded infrastructure attempt

The initial no-skill simc/HAL session was interrupted by host low-battery hibernation and a provider request timeout before its six-hour limit. It is excluded from comparison, with all raw evidence and costs retained: 974.388 monotonic seconds, 4310.783 wall seconds to its last message completion, **at least 594,089 total tokens** and **at least 47,561 uncached input plus output**; one request lacks usage. Its few successful unit probes do not implement C05. A fresh byte-identical replacement is queued after the primary cohort, without hints or previous outputs. [environment-interruption.json](environment-interruption.json) and [retry-plan.json](retry-plan.json) disclose the cause and replacement order.

The current [summary.json](summary.json) and [results.csv](results.csv) contain only collected attempts; the summary separates valid-comparison totals from excluded infrastructure costs. Queue state alone is not a correctness result. Final comparison conclusions require the remaining three valid arms and their independent reviews.
