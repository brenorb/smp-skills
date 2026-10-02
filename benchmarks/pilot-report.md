# SimplicityHL with Simplex: local skill and Luna High benchmark

> **Superseded pilot, not a completed workflow benchmark.** The `r1-*` and `r2-*` runs below only generated file contents. Luna did not initialize, compile, test, or debug those projects itself. The user rejected that protocol on 2026-10-01. These records are retained as pilot evidence; the active goal requires fresh tool-enabled Luna chats completing the engineering workflow themselves. Their results will be reported separately under `benchmarks/workflow/`.

The reusable skill is [`skills/simplicityhl-simplex/SKILL.md`](skills/simplicityhl-simplex/SKILL.md). It is local to this repository and was **not installed** in any agent skill directory. The repository is private: https://github.com/brenorb/smp-skills.

The skill was written from https://docs.simplicity-lang.org/ and https://github.com/BlockstreamResearch/smplx, then tested on the first five requests in the user's anonymized contract recreation set. Only C01–C05 are included. Source revisions and binary/document hashes are recorded in [`benchmarks/toolchain.json`](benchmarks/toolchain.json).

## Results, 2026-10-01

Every attempt used a new Codex desktop chat configured as **`gpt-6-luna`, reasoning effort `high`**, independently verified in its persisted turn context. The model received only its contract request, a small artifact-output instruction, and the frozen skill, including its references. No answer, reference implementation, grader, earlier attempt, or compiler feedback was included.

| Case | Initial skill: outcome | Initial time / tokens | Revised skill: outcome | Revised time / tokens |
| --- | --- | --- | --- | --- |
| C01 | Compile failure: built-in aliases redeclared | 11.396 s / 35,742 | Pass: 5 execution cases | 12.802 s / 36,075 |
| C02 | Pass: 7 execution cases | 23.417 s / 36,324 | Pass: 7 execution cases | 20.578 s / 36,622 |
| C03 | Pass: 13 execution cases | 34.131 s / 36,520 | Pass: 13 execution cases | 31.086 s / 36,890 |
| C04 | Compile failure: built-in aliases redeclared | 25.094 s / 36,538 | Qualified pass: 14 execution cases | 21.033 s / 36,574 |
| C05 | Pass: 33 execution cases | 41.386 s / 37,475 | Pass: 42 execution cases | 28.997 s / 36,970 |

Initial skill: **3/5 compile**, 53 executed cases pass. Revised skill: **5/5 compile**, **81/81 execution cases pass**. Total across all ten attempts: **365,730 tokens**, **249.920 seconds of summed agent turn time**. Revised round alone: **183,131 tokens**, **114.496 seconds summed agent time**; its concurrently launched chats span approximately 32 seconds from first turn start to last completion. Initial round elapsed span was 158 seconds because C01 was inspected before C02–C05 were launched.

These are one sample per case per skill version, not a statistical estimate of reliability. None exceeded the predefined 300-second reasonable-time limit. Maximum attempts were bounded at three per case; only two were needed. The revised round repeats successful cases as regression checks of the same final skill.

### What changed

The first round demonstrated that Luna sometimes interpreted type descriptions such as `Pubkey = u256` as declarations to copy. SimplicityHL already provides those aliases and rejects their redeclaration. Worse, Simplex 0.0.12's discovery can silently skip an unparseable source: a fresh project may produce an output-path IO error; an existing output directory can produce a zero exit code with an empty `sources` map. Therefore a zero exit code alone did not establish compilation.

Revision `35484a8` explicitly prohibits built-in alias redeclarations, explains that the aliases in the reference are descriptions, and requires metadata coverage for every entrypoint. C01 and C04 were retried in completely fresh chats, and all five cases were repeated with the revised skill. No Luna-generated contract was manually repaired. Baseline failed outputs are retained verbatim.

### C04 qualification and timelock scope

C04's request describes behavior in terms of current chain height. Luna correctly documents that a standalone SimplicityHL predicate cannot read current chain height or automatically expire a cooperative path. It implements an always-available two-signature path plus a sender-only path with `check_lock_height(1000)`. The independent tests validate this disclosed implementation, not a strict chain-height branch switch. The request does not explicitly prohibit cooperation after the timeout; the cooperative path remaining available is documented rather than scored as an undisclosed violation.

Transaction lock height is not current chain height. Exact inclusion boundaries depend on consensus finality (including strict `nLockTime` inclusion rules), and those boundaries were **not** tested on a live chain. For C05, agreement remains immediate, and the refund uses current-input BIP68 sequence parsing with transaction version at least 2; deprecated transaction-wide relative-lock jets are avoided.

## Closed-book isolation and audit

The agent was explicitly prohibited from all tool calls, file reads, web access, delegation, and other-chat access. Each prompt contains the complete frozen skill so no reads are necessary. **All ten transcripts contain zero agent tool calls**, including shell, browser, search, and app tools. Therefore no external lookups occurred. Chats inherit the desktop app's ordinary system instructions/tool descriptions and skill catalog, which cannot be removed by `create_thread`; the agent did not invoke or load anything from those catalogs. This is instruction-based confinement audited from actual transcripts, not an OS network sandbox.

The app delivers the creation prompt inside a `create_thread` tool-output envelope and HTML-escapes some characters. The collector decodes that envelope and verifies it matches the saved prompt. This delivery mechanism is not an agent-initiated tool call. The skill remains uninstalled.

This benchmark measures **single-pass project synthesis**. To prevent external reads completely, Luna was not allowed to run its own compiler. The supervising agent materialized the exact response and ran Simplex and the independent grader afterward. Thus the results do not measure Luna's autonomous compiler/debugging loop or a full deployment workflow.

## Validation and preserved evidence

For each attempt, `benchmarks/runs/<run>/` contains:

- The exact prompt, skill snapshot, skill commit/hash manifest, and unchanged final response.
- Exact emitted project files and Simplex build results/artifacts.
- Model/effort confirmation, actual token usage, actual turn duration, prompt-delivery match, and tool-use audit.
- An explicit parent-authored ABI adapter, concrete execution vectors, and machine-readable results.

The independent Rust grader uses SimplicityHL 0.7.2 and rust-simplicity's `BitMachine`. It instantiates the emitted source with real public-key parameters, builds an Elements transaction environment including the instantiated CMR/control block/genesis hash, signs its actual `sig_all_hash` with deterministic test-only keys, and evaluates the satisfied program. It checks all signature-presence subsets, invalid signatures including extra invalid signatures, key/hash mismatches, modified outputs after signing, delay boundaries, disabled/time-based sequence flags, old transaction versions, and an unrelated delayed input. It also checks malformed payloads for the first-round pair-based escrow. ABI adapters change only parameter/witness names and encoding; they never alter contract source. Every successful case includes positive executions, not only expected parse/verification failures.

There are no live-chain broadcasts, deployment claims, or tests requiring private production keys. Generated Rust bindings are preserved but were not separately compiled as an SDK application. The skill's frontmatter was validated with the skill-creator validator; behavioral evaluation is the evidence above.

## Measurement definitions

Token counts come from each chat's `token_count.info.total_token_usage` and agree with the desktop thread record. They include the entire app/system context, supplied prompt, cached input, and generated output. They are not skill-only token counts or uncached billing estimates. Cached input is a subset of input tokens; reasoning output is a subset of output tokens and must not be added again. Detailed categories are in [`benchmarks/results.csv`](benchmarks/results.csv) and [`benchmarks/summary.json`](benchmarks/summary.json).

Time is the recorded `task_complete.duration_ms`, from turn start to completion. Summed time counts overlapping chats independently. Reading docs, preparing the skill, supervising, compiling, and running the grader are outside these Luna measurements. No token counts or time values were estimated by Luna.

## Reproduce validation

Download the pinned Simplex 0.0.12 release into `.tools/` and verify the hashes in `toolchain.json`. This repository does not commit tool binaries, upstream source clones, or document downloads.

```sh
cargo build --locked --offline --manifest-path benchmarks/grader/Cargo.toml
python3 scripts/grade_run.py r2-c01
python3 scripts/grade_run.py r2-c02
python3 scripts/grade_run.py r2-c03
python3 scripts/grade_run.py r2-c04
python3 scripts/grade_run.py r2-c05
python3 scripts/report_benchmarks.py
```

Offline Cargo requires pre-provisioned dependencies. `scripts/prepare_run.py CASE RUN` freezes a fresh prompt/skill snapshot. Create a new desktop chat with the saved prompt and model/effort above. After it completes, `scripts/collect_run.py RUN THREAD_ID` collects only that authorized chat from the user's local Codex history, checks the no-tools policy, materializes its response without repairs, and runs Simplex. A new ABI adapter is needed if the emitted interface changes. The hidden vectors and grader must never be supplied to Luna.
