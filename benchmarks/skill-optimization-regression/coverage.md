# Complete source coverage

Working corpus: corrected root source frozen on 28 October 2026. All 24 source requests are preserved verbatim in `private/sources/requests.md`. The scored suite contains 28 expert-review tasks across 22 source families; none has a bundled executable oracle.

| Source ID | Scored task IDs | Scope and remaining evidence gap |
| --- | --- | --- |
| C01 | C01 | Expert predicate-equivalence review only; no executable oracle is bundled or claimed. |
| C02 | C02 | Expert predicate-equivalence review only; no executable oracle is bundled or claimed. |
| C03 | C03 | Expert predicate-equivalence review only; no executable oracle is bundled or claimed. |
| C04 | C04 | Expert predicate-equivalence review only; no executable oracle is bundled or claimed. |
| C05 | C05 | Expert predicate-equivalence review only; no executable oracle is bundled or claimed. |
| C06 | C06 | Expert predicate-equivalence review only; no executable oracle is bundled or claimed. |
| C07 | C07 | Expert predicate-equivalence review only; no executable oracle is bundled or claimed. |
| C08 | C08 | Expert predicate-equivalence review only; no executable oracle is bundled or claimed. |
| C09 | C09 | Expert predicate-equivalence review only; no executable oracle is bundled or claimed. |
| C10 | Excluded | No practical positive witness is known; negative-only execution cannot establish liveness or full correctness. Raw request preserved. |
| C11 | Excluded | No practical positive witness is known; negative-only execution cannot establish liveness or full correctness. Raw request preserved. |
| C12 | C12 | Expert predicate-equivalence review only; no executable oracle is bundled or claimed. No matching positive transaction fixture is established for the fixed digest. |
| C13 | C13 | Expert predicate-equivalence review only; no executable oracle is bundled or claimed. Historical audit does not establish valid signed-spend positives for every scheme. |
| C14 | C14 | Expert predicate-equivalence review only; no executable oracle is bundled or claimed. Historical audit does not establish valid signed-spend positives for every scheme. |
| C15 | C15 | Expert predicate-equivalence review only; no executable oracle is bundled or claimed. Historical audit does not establish valid signed-spend positives for every scheme. |
| C16 | C16 | Expert predicate-equivalence review only; no executable oracle is bundled or claimed. Historical audit does not establish valid signed-spend positives for every scheme. |
| C17 | C17 | Expert predicate-equivalence review only; no executable oracle is bundled or claimed. Historical audit does not establish valid signed-spend positives for every scheme. |
| C18 | C18 | Expert predicate-equivalence review only; no executable oracle is bundled or claimed. Historical audit does not establish valid signed-spend positives for every scheme. |
| C19 | C19 | Expert predicate-equivalence review only; no executable oracle is bundled or claimed. Standalone predicates do not establish complete, conserved multi-input transaction lifecycles or host correctness. |
| C20 | C20 | Expert predicate-equivalence review only; no executable oracle is bundled or claimed. Standalone predicates do not establish complete, conserved multi-input transaction lifecycles or host correctness. |
| C21 | C21 | Expert predicate-equivalence review only; no executable oracle is bundled or claimed. Standalone predicates do not establish complete, conserved multi-input transaction lifecycles or host correctness. |
| C22 | C22 | Expert predicate-equivalence review only; no executable oracle is bundled or claimed. Standalone predicates do not establish complete, conserved multi-input transaction lifecycles or host correctness. |
| C23 | C23-01, C23-02, C23-03, C23-04, C23-05, C23-06, C23-07 | Expert predicate-equivalence review only; no executable oracle is bundled or claimed. Standalone predicates do not establish complete, conserved multi-input transaction lifecycles or host correctness. |
| C24 | C24 | Expert predicate-equivalence review only; no executable oracle is bundled or claimed. Requires a cryptography-qualified reviewer; reference reconstruction fixtures are not execution of a recreated verifier. |

C23 is split because each of its seven numbered predicates has its own explicit acceptance relation and pinned main implementation. Shared host-script construction remains context and must be disclosed where needed. C19–C22 remain whole tasks: their branch interactions are part of the request and are reviewed together. C24 is a whole-verifier expert task, not a claim that a newly recreated verifier has passed reference vectors.

The prior documentation audit and correction source review are provenance, not fresh benchmark results. This packaging run performs structural checks and report validation only.
