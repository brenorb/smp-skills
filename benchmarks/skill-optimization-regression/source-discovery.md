> Status update: the requester subsequently prioritized useful evaluation over an exact count and authorized the corrected root source as the working corpus. The suite now includes 28 expert-review tasks across 22 source families, splits the seven distinct C23 predicates, and excludes C10/C11 from scoring. The discovery below records the earlier count/version investigation; see [coverage.md](coverage.md) for the current import decision.

# Source discovery — 28 October 2026

The root `/Users/brenorb/code/PROJECTS/BLOCKSTREAM` contains **24 contract requests, C01–C24**, and a matching implementation index. No unambiguous 30-case optimization corpus was established. At the time of discovery, the suite was empty with status `source-count-ambiguous`; the status update above supersedes that gate.

## Coverage

All six root-level Markdown files were inventoried. Their bytes, SHA-256 hashes, paths, roles, and case IDs are recorded in [source-discovery.json](source-discovery.json). The only other root-level regular file was `.DS_Store`. Discovery also inspected the existing correction archive and audit metadata inside `smp-skills`; it did not search unrelated projects or rerun upstream implementations.

| Root document | What it establishes |
| --- | --- |
| `anonymized-contract-recreation-set.md` | Exactly 24 request headings, C01–C24; shared conventions and detailed expected acceptance predicates. |
| `anonymized-contract-implementations.md` | Exactly 24 index rows, C01–C24; commit-pinned main implementations and supporting references. |
| `SimplicityHL documentation audit report.md` | Explicit C01–C24 scope; historical execution and workflow observations, with partial outcomes. |
| `SimplicityHL documentation audit report-summary.md` | Confirms the same 24-case scope and summarizes limitations; its 22 findings are documentation findings, not additional benchmark cases. |
| `agentic-engineering-problems.md` | General agent engineering discussion; no additional contract case set. |
| `agentic-engineering-talk.md` | General agent engineering talk; no additional contract case set. |

## Why 30 remains ambiguous

C23 explicitly requests **seven separate predicates**: creation, pool-A swap/add, pool-B swap/add, pool-A removal, pool-B removal, LP-reserve addition, and LP-reserve removal. Counting each of those separately would give `23 other requests + 7 C23 predicates = 30` units. This is a plausible explanation of the count, but the source and review records label the set as **24 cases**. There is no verified instruction or manifest making those seven predicates independent optimization examples. They share host-script construction and protocol context, so splitting them also requires a deliberate task and scoring design.

No C25–C30 requests appear in the root corpus. No cases were relabeled or split during the initial discovery. The later authorized C23 split preserves source-family IDs and records every derivation.

## Provenance and outcome limits

The root request and implementation-index files match the **corrected** copies in `benchmarks/spec-corrections-2026-10-09/corrected/` byte for byte. The archive also preserves distinct original versions, both with the same 24 IDs. Its README explicitly says historical workers received earlier requests and their results must not be rescored as though they received the corrected requests.

The corrected set has a complete 24-case static source review (`reviews/all24-round2.json`), which reports no remaining major or minor mismatch and records six pinned repositories and 60 source files. That review explicitly excludes a new worker benchmark and formal equivalence proof. The documentation audit reports partial execution/workflow outcomes. C10/C11 have no practical positive witness; C12 lacks a matching positive transaction fixture; later cases have additional behavioral coverage gaps. These records supply useful expected predicate semantics and provenance, but do not establish a complete set of 30 runnable acceptance/rejection oracles.

## Initial import questions and subsequent resolution

The initial discovery asked whether the intended unit was the 24 request IDs, 30 units obtained by splitting C23, or another 30-example source version, and which original/corrected version was used for optimization. The user then authorized proceeding with the corrected root source without resolving historical exposure. The current suite freezes those bytes and supplies expert review criteria while preserving known executable-oracle limitations. The subsequent user clarification resolved this import gate: the current manifest uses the corrected source, records a dynamic task count, and treats missing executable evidence as an explicit limitation.
