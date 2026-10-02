# Failure attribution audit

This audit corrects the interpretation of the completed benchmark following the user's methodological feedback. An observed agent mistake does not establish a skill defect. The original prompts, skills, projects, transcripts, and measurements remain unchanged. No new skill edit or Luna run was performed for this audit.

## Findings from the received skill and actual trace

| Observation | Evidence available before the mistake | Best-supported classification | Meaning of the earlier change |
| --- | --- | --- | --- |
| C01 duplicates `pub mod artifacts;` | The initial reference presented manual Cargo/lib.rs setup and then described init, without stating that init already writes the declaration. Luna inspected several scaffold files but omitted src/lib.rs before appending the declaration; it read lib.rs only after E0428. | Mixed: agent inspection omission plus plausible skill ambiguity about manual versus initialized setup. Neither alone is established as the sole cause. | Clarifying initializer output is a defensible documentation improvement, not proof that the original wording caused the error. |
| Duplicate/concurrent Cargo commands and lost session handles | Shell-tool result schemas provide session IDs. Luna wrappers repeatedly displayed only result.output, then relaunched commands. C03 also ran check and test concurrently in one project. Five concurrent cold projects amplified waiting. | Agent tool-handling mistakes plus environment contention. No wrong SimplicityHL/Simplex instruction caused those commands. | Session/serialization advice is a compensating workflow guardrail, not correction of an incorrect domain fact. Faster retries do not prove this advice caused the improvement. |
| C02 assumes the supplied hash differs from fixture key 1 | In w1-c02 Luna wrote test_key_hash and used it in a positive test, but did not compare the computed hash with REQUESTED_HASH before labeling that literal a mismatch. The initial skill did not claim the hashes differed. In w2-c02 the received testing reference explicitly said never to assume a fixture key differed from the supplied literal, and exposed pubkey_hash; Luna still made the same assumption. | Strong evidence of agent verification/instruction-following error. The available record does not establish missing or incorrect skill context as the cause. | The hash helper is useful fixture ergonomics. Stronger warnings are compensating guidance; w3 passing once is consistent with usefulness but does not demonstrate causal effectiveness or an original skill defect. |
| C03/C04 copy the fixture into a nonexistent directory | The initial reference directed a copy to tests/common/mod.rs. Init creates tests but not tests/common. It did not spell out creating that parent directory. Luna attempted the copy, then recovered after the filesystem error. | Plausible incomplete setup recipe, alongside a routine agent filesystem mistake. More directly attributable to a missing prerequisite than the hash or Cargo cases, but not proof of sole causation. | Adding mkdir makes the recipe complete and is a narrow, generalizable clarification. |
| C02 borrowed Rust helper lacks lifetimes | The skill's usage example passes inline arrays. Luna independently introduced a helper returning borrows from two inputs without explicit lifetimes, then repaired it from compiler diagnostics. | General Rust coding mistake by the agent, not evidence that SimplicityHL skill information was wrong. | Inline-array advice is an optional simplicity guardrail, not a necessary domain correction. |
| Wrapper --help, relative launcher paths, patch formatting/matching | Usage/example paths and ordinary editing tools were supplied. Agents self-recovered. The wrapper lacked a conventional successful --help handler. | Agent/tool-interface issues, not SimplicityHL skill defects. | Preserve as operational errors; do not add domain rules for each incidental failure. |

Evidence is in the frozen skill and transcript files under `w1-c01`, `w1-c02`, `w1-c03`, `w1-c04`, and `w2-c02`. In particular, the initial C01 scaffold-read command excludes src/lib.rs; C02's initial patch contains both the computed-hash positive test and the unverified literal-hash negative test; the second C02 patch repeats that error despite its received warning.

## What the completed experiment establishes

The agents completed the requested workflows and final contracts passed the documented checks. The experiment does not establish that every observed mistake was caused by the skill or that every added instruction improved outcomes. Only one attempt per case/version was sampled, several guidance changes were bundled, and scheduling changed from concurrent to sequential. Agent variance, adherence, tool observability, and environment contention remain alternative explanations.

The third C02 run avoided the hash mistake. This is an observation, not an attribution result. The benchmark's success measurements remain valid; stronger claims about why a change worked are unsupported.

## Gate for future skill changes

1. Identify the precise failing action and the expected behavior; distinguish implementation, test expectation, tool invocation, and environment failures.
2. Read the exact skill snapshot and the references actually retrieved before that action. Check for incorrect facts, contradictions, misleading examples, and genuinely missing prerequisites.
3. If adequate guidance was present but ignored, or the agent invented an unrelated assumption, classify it as an agent mistake. Ordinary mistakes that the compiler/tests expose and the agent repairs are part of a healthy development loop.
4. Change domain guidance for a demonstrated error or a defensible, generalizable ambiguity/missing prerequisite. Avoid accumulating case-specific reminders for every typo or lapse.
5. A guardrail compensating for repeated agent mistakes may still be worthwhile, but label it as compensation and evaluate its success/time/token tradeoff; do not relabel the original skill as incorrect.
6. To test causal effectiveness, keep model, toolchain, fixture, harness, scheduling, and task fixed; isolate the change and compare multiple fresh attempts, including the original guidance. Do not infer causality from one successful retry or a confounded speed comparison.

No further benchmark was launched because the feedback requested diagnosis before intervention, and the existing traces suffice to correct the attribution claims without spending more Luna runs.
