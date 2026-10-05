# C05: Simplex, simc/HAL, and matched no-skill controls

**The simc/HAL skill produced the only independently validated contract: 42/42 policy checks passed on unchanged agent source. None of the four sessions completed the full engineering workflow.** That skilled attempt executed one successful sender refund with HAL but timed out before agreement or rejection execution tests and a final report. The Simplex-skilled attempt produced a near-correct implementation that did not compile. Neither no-skill control produced a C05 implementation.

All four attempts used OhMyPi 18.6.0, the local `incoai/Qwen3.8-27B-Splash` model, low reasoning verified in actual API requests, fresh sessions/workspaces, 1,200 seconds, and 16,384 tokens per completion. They ran sequentially in the order below. Skill/tool snapshots were frozen at commit `7112e18` before the first trial and stayed unchanged. See [the protocol](README.md) and [pinned versions/hashes](protocol.json).

| Condition | Agent time | Reported total tokens¹ | Uncached input + output¹ | Unchanged C05 source | Own execution tests | Full completion |
|---|---:|---:|---:|---|---|---|
| simc/HAL, no skill | 20:00.5 | ≥697,909 | ≥84,309 | No implementation | None | No |
| Simplex skill | 20:00.4 | ≥803,526 | ≥90,246 | Parser failure | 0/7 test groups pass; compilation-stage failures | No |
| Simplex, no skill | 20:00.4 | ≥832,268 | ≥85,100 | No implementation | None | No |
| simc/HAL skill | 20:00.8 | ≥846,738 | ≥90,258 | **42/42 independent checks pass** | One refund acceptance; no agreement/rejection execution | No |

¹ Every attempt ended with a deadline-interrupted request lacking a usage record. Token totals are lower bounds, not estimates of complete usage. Cached prompt tokens are a subset of input and reasoning tokens a subset of output; neither is added twice. Uncached input plus output is not a billing estimate.

The four agents used **80:02.1 summed agent time, ≥3,180,441 reported tokens, and ≥349,913 uncached input plus output tokens**. These exclude supervisor research, skill authoring, tool provisioning, inspection, and grading. Two mechanical OMP preflights separately used 35.668 seconds, 36,207 total tokens, and 11,535 uncached input plus output tokens. The first preflight had a supervisor extension fault and was excluded; the corrected smoke passed. Parent-only CLI/runtime checks also remain separately labeled.

## What happened and who caused it

**simc/HAL without a skill:** Qwen made 60 actual CLI calls, mostly help and syntax probes. Two unit-only programs compiled, but neither was an escrow. There was no transaction execution. This is a no-skill language-discovery failure, not evidence of a defect in a skill that was absent. [Review](c05-hal-control/review.json).

**Simplex with its skill:** Qwen initialized the project, copied the supplied generic execution fixture unchanged, authored source/tests, and invoked build and tests. It first requested writing the contract about 14 minutes into the session. Two agent-written Rust helper mistakes delayed testing: using `Display` on a `Debug`-only failure type and introducing a non-exhaustive match while repairing it. Its SimplicityHL source omitted the semicolon after a non-tail `match`. The supplied language reference already includes that exact carry-check pattern with the semicolon. Its own witnesses also used `Left(a,b,c)` despite the skill explicitly requiring `Left((a,b,c))` for a tuple payload. These are observed agent errors against correct supplied guidance; this attempt does not establish a skill defect. [Review](c05-simplex-skill/review.json).

Simplex build returned success with empty source metadata after skipping the malformed source. The skill's source-coverage check and normal Rust compiler-probe test address this bug without simc/HAL access. Qwen actually ran the probe and received the parser error, but did not repair it before the deadline. All seven own test groups failed at compilation, not policy execution. The independent grader also rejects the unchanged source. [Discovery diagnostic explanation](simplex-diagnostics.md).

To identify that syntax error, the supervisor inserted the single semicolon in a **separate, excluded copy after the session ended**. That copy compiles and passes 42/42 independent checks. It was never supplied to any agent and is not a benchmark success. This diagnosis shows the actual policy logic was close; it does not rescue the failed session or its malformed own witnesses. [Excluded diagnosis](c05-simplex-skill/supervisor-diagnostics/README.md).

**Simplex without a skill:** Qwen initialized and built the generated P2PK scaffold, then explored language/type syntax and a test macro. The offline test invocation reported zero tests because the generated macro test was skipped. A later Rust type probe failed compilation. There was no C05 implementation, and final source metadata was empty. Scaffold builds and probes do not count as escrow compilation or tests. [Review](c05-simplex-control/review.json).

**simc/HAL with its skill:** Qwen requested writing the target about 9 minutes 35 seconds into the session. It made the same non-tail-match semicolon mistake initially. simc printed source locations for the malformed function and the unexpected following expression. Qwen removed the unnecessary carry match; the bounded signature count still cannot overflow. Compilation then succeeded. It also corrected a test-key transcription and a wrong JSON pointer without hints. The skill supplies the correct key and describes top-level compiler output. No skill defect was established by these mistakes. [Review](c05-hal-skill/review.json).

It instantiated the contract with deployment keys/delay, derived its address, created six sequence configurations, attached consistent UTXOs/commitments, and generated actual signatures. It completed exactly **one** `hal-simplicity simplicity pset run`: sender refund at sequence 1000, version 2, JSON `success: true`, nine executed jets. Preparing other transactions/signatures and announcing remaining tests do not establish execution. Its last assistant text was interrupted progress, not a completed final report. The supervisor's 42 checks then passed on the byte-identical agent source. [Native refund execution](c05-hal-skill/project/c05/out/run_R1.json), [independent results](c05-hal-skill/execution.json).

## Restrictions and interpretation

No agent had a shell, interpreter, browser, search, dependency-source access, other skill, C05 reference implementation, sibling run, hidden grader, or parent hints. A custom CLI tool exposed only its assigned native executables. Simplex conditions could not call simc/HAL; simc/HAL conditions could not call Simplex. Child processes denied all network access, including loopback. Filesystem tools allowed editing owned files and reading the supplied skill. Mechanical field references/encoding transported CLI data without implementing contract logic or tests.

Private toolbox reads were attempted and blocked in every condition. A Simplex test call missing the required offline flag was blocked; a wrong HAL JSON pointer was rejected and corrected. Audits found no successful prohibited information/tool access. Trusted Simplex internally invokes cached Cargo/Rust/nextest; authored Rust tests were inspected for auxiliary process spawning or outside/network reads. The copied skill and executable hashes stayed unchanged. This is a review of observed accesses, not a proof against every possible sandbox escape.

The Simplex initializer alone was patched to use pinned dependency version `=0.0.12`, eliminating its crates.io lookup. Its source-discovery/compiler/test behavior was unchanged, and both Simplex conditions used the same binary. simc/HAL interoperability was preflighted on a generic signed P2PK program and additionally exercised by Qwen's actual C05 refund. Different underlying simplicity-lang versions are disclosed in the protocol; this does not establish compatibility for every jet.

The independent checks cover exactly-two signature combinations, invalid extra signatures, wrong refund roles, transaction mutation, relative-delay boundaries, disable/time flags, version 1, and an unrelated delayed input. They execute or reject with the real compiler, Schnorr signatures, and a synthetic Elements environment. They do not establish funding, broadcast, node inclusion, or real UTXO age.

This is **one attempt per condition on a development case**, not a holdout or a measured success probability. The no-skill controls omit all skill resources, including the Simplex test fixture; they measure the complete package benefit. HAL versus Simplex also changes workflow, so a single outcome cannot isolate a particular instruction's causal effect. The observed benefit is a correct unchanged contract and one real execution with simc/HAL; reliable autonomous completion remains unproven. Long reasoning/planning and late implementation occurred despite the requested low effort and advice to compile promptly. Correct existing guidance should not be rewritten merely because Qwen ignored it.

## Evidence

[results.csv](results.csv) and [summary.json](summary.json) contain measured outcomes. Each condition preserves its prompt, skill snapshot, hashes, actual requests/SSE usage, native CLI argv/stdout/stderr, tool-policy log, unchanged final project, access audit, supervisor review, and grading results or an explicit no-target status. Interrupted progress is kept in `last-assistant-text.md`; `response.md` represents only a completed final response. Original failures remain intact.

Both skills are repository-local and **uninstalled**: [Simplex](../../skills/simplicityhl-simplex/SKILL.md), [simc/HAL](../../skills/simplicityhl-simc-hal/SKILL.md). Preparation/rerun commands and the excluded setup fault are documented in [README.md](README.md).
