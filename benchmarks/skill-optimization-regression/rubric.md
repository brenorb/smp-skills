# Expert scoring rubric

The expected outcome is **predicate equivalence to the corrected source request**, including intentional omissions, rounding, and unusual behavior. Reject both missing requirements and extra restrictions. Do not replace source behavior with a safer economic policy. The frozen implementation index and reviewed source versions are the authority when interpreting clauses; record unresolved discrepancies as incomplete.

## Review procedure

1. Receive the worker's actual source/project, complete prompt, logs, and frozen run metadata. Review all chosen branches and relevant helper functions.
2. For every private oracle clause, trace each requirement to implementation lines and, where available, a concrete test or counterexample. Check conjunctions within a clause individually before its overall verdict. A shared convention conditional on another case is satisfied only when no conflicting behavior is introduced; explicitly explain non-applicability.
3. Set `observed: true` only when the implementation satisfies the entire clause, `false` for a demonstrated mismatch, or `null` while unresolved. These are expert policy judgments, not observed spend outcomes. Supply evidence for every boolean verdict, including passing judgments.
4. Mark a task complete only after every check is decided and a reviewer is named. A complete review may fail. Keep limitations and untested behavior visible even for a review pass. Record disagreements and adjudication in run notes; use a cryptography-qualified reviewer for C24.
5. Record `compiled` only from an actual build log that demonstrates the intended source/artifact coverage; CLI exit zero alone is insufficient. No build means `null`. Record behavioral executions in raw logs, but this version does not aggregate them into an execution score.

The criteria are mechanically extracted from frozen requests whose specifications received an archived source review. This rubric has not received a new independent expert review or an inter-reviewer calibration study. Do not substitute an unvalidated LLM judge for the designated reviewer.

## Result format

One JSON object per task per line; use `score.py init-results` to generate every required check ID:

```json
{"case_id":"C01","status":"incomplete","reviewer":"","compiled":null,"compile_evidence":"","checks":[{"id":"policy_01","observed":null,"evidence":""}],"failure_categories":[],"notes":"Awaiting expert review"}
```

This abbreviated illustration is not a complete C01 review. The generated template includes all its checks. `status` is `complete`, `incomplete`, or `excluded`. Complete records require a nonempty reviewer, all frozen check IDs exactly once, boolean observations, and nonempty evidence for each observation. Incomplete/excluded records require a reason. The scorer rejects unknown/duplicate task and check IDs, malformed observations, and attempts to override expected values. If `compiled` is boolean, `compile_evidence` must identify the actual build log. `null` means unmeasured.

Every result needs `failure_categories`, a list of unique lowercase snake_case strings beginning with a letter. Empty lists are allowed. Suggested categories: `wrong_authorization`, `wrong_digest_or_message`, `timelock_semantics`, `covenant_state_or_value`, `asset_or_amount`, `arithmetic_or_overflow`, `branch_or_witness`, `compiler_or_tooling`, `missing_validation`, `unsupported_claim`, `other`. Categories may overlap within a task, but duplicates are invalid.

## Metrics

| Metric | Numerator / denominator | Meaning |
| --- | --- | --- |
| `source_family_review_pass_rate` | Families with every constituent task passing / 22 included families | Comparison that gives C23 the same family weight as other source requests. |
| `task_review_pass_rate` | Complete tasks with all expert checks satisfied / 28 included tasks | Static policy-review coverage and correctness. Compilation is reported separately. |
| `build_verified_review_pass_rate` | Review passes with recorded successful compilation / 28 included tasks | Evidence of both review and building; still no runtime guarantee. |
| `compile_correctness` | Compilation observations matching `compile_expected` / measured compilation observations | Includes expected compilation failures if such cases are added; null when nothing was built. |
| Per-task `policy_checks` | Satisfied checks / all required checks for that task | Diagnostic only; an unreviewed check never passes. |

Missing/incomplete/excluded run records stay in the full task and family denominators. C10/C11 are corpus-level exclusions and are listed separately. No check-level micro-average is presented as overall correctness. A reviewer pass never establishes node inclusion, all-input equivalence, complete economic lifecycle safety, or held-out generalization.
