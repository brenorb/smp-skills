# C05 Luna high benchmark cohort

Launched in parallel on 2026-10-06 as three fresh Codex project chats using `gpt-6-luna` with high reasoning. Each run has its own workspace, prompt, metadata, tool snapshot, and—where applicable—frozen skill snapshot.

| Run | Condition | Duration | Observed validation | Chat |
|---|---|---:|---|---|
| `simplex-skill` | Simplex skill; closed-book prompt | 2m 46s | 5/5 transaction tests and offline Rust binding check passed | `01a111af-fc71-7cb3-9545-c7e53ae73fdc` |
| `simc-hal-skill` | simc/HAL skill; closed-book prompt | 5m 12s | 10/10 signed PSET execution cases passed | `01a111af-fea1-7803-91cf-f2c4c5fccb9f` |
| `no-skill-docs` | No skill; official docs site allowed | 17m 58s | ABI/CMR smoke test passed; signed transaction cases were not run | `01a111b0-00bc-7fe0-8c12-66e41b8ebd73` |

The run counts describe different test suites and are not a common score. All three final reports say that the cooperative branch remains available after 1,000 blocks; the relative lock gates sender refund only.

The launcher uses macOS `sandbox-exec` to deny network access to child shell commands. Browser/web access is governed by each run's prompt because Codex project chats expose that capability; the two closed-book runs are instructed not to use it, while the docs-only run is instructed to stay on the official docs host. This is a tool-level limitation, so the prompts and chat transcripts should be checked when collecting results.

Each run's `metadata.json` records model, reasoning effort, tool hashes, skill hashes, workspace, prompt hash, chat ID, duration, and outcome. The agent-created source, tests, and result files are under each run's `workspace/`.
