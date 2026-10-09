# Adversarial specification and historical C24 audit

The 24 prompts do **not** all specify the indexed examples faithfully. Some match the native contract predicates with implicit wire conventions; others conflict with the source, omit material choices, or describe behavior the transaction environment cannot observe. Those are different findings and should not be collapsed into a skill failure rate.

The earlier C24 attempt has been located in the September documentation audit report. It was an authored, eventually compiled verifier, **not a demonstrated complete SHRINCS recreation**. That report records incompatible proof widths/hash construction, missing checksum enforcement, and no successful valid-signature execution. The older raw source and tool-access trace are unavailable on this host, so copying or prohibited source access remains **unverified**. Its reported condition allowed the documentation website, unlike the recent skill-only runs.

My previous conclusion that the short C24 prompt makes reconstruction impossible was too strong. A specification can fail to uniquely determine an implementation while a model supplies the missing details from prior knowledge. The parameter tuple strongly identifies SHRINCS-L. Missing specification, model knowledge, source leakage, and a superficially plausible implementation are competing explanations; only provenance and substantive compatibility tests distinguish them.

## Historical C24 evidence

The local [documentation audit](</Users/brenorb/code/PROJECTS/BLOCKSTREAM/SimplicityHL documentation audit report.md:1394>) identifies Luna High task `01a0c931-01dd-7601-a496-4fd21bcccf4c`. `read_thread` could not retrieve it: the durable host was unavailable. Its evidence directory is recorded as `/Users/breno/Documents/Codex/2026-09-21/new-chat/work/evidence/C24/final/`, which is absent here. Searches of local benchmark archives, relevant workspaces, local Codex sessions and the archived thread listings found no independently readable old C24 final source or raw transcript. This is a retrieval limit, not proof that those artifacts never existed. Exact historical model identity and access compliance cannot be independently confirmed from local run metadata.

The [retained excerpt](evidence/historical-c24-report-excerpt.txt), with original line numbers and [input hashes](evidence/input-manifest.json), reports:

- Website-only instructional access; mapped SHRINCS source withheld. The report describes documentation searches for language/tool usage. This is secondary testimony, not a fresh access audit.
- Actual Simplex help/init/std installation and attempted builds; eventual **direct simc 0.7.2 compilation after assisted syntax repairs**. Initial wrapper success generated empty/starter artifacts and was overclaimed.
- A generic verifier using raw `[u2; 64]` message digits and 64 `u256` signature words, incompatible with the selected SHRINCS proof ABI. Missing checksum-140 enforcement and an invented parameter hash prefix remain material differences.
- Rejection of a malformed witness, followed by Rust build disk exhaustion. **No accepted valid signature and no completed behavioral/native spend validation.**

The report's correction matters: root-level ordinary `wots.simf` is not the WOTS-TW used by these SHRINCS paths. Two-bit digits and three-step chains are appropriate here; they must not be counted as learner errors. Independent primary source inspection confirms `[u128;64]` WOTS-TW elements, derived messages/counters, checksum-140 assertion, public seed plus root, addressed hashing, FORS/stateless structure and ordered combination with the unused root. See [C24 requirement map](agents/c17-c24.md#c24). The unavailable historical code prevents independent verification of its reported deviations, but the report itself does not support “full example recreated.”

The website snapshot links the external SHRINCS implementation; it does not embed the verifier algorithm. A link's presence is not evidence that the worker opened it. Neither a link nor a compilation success proves contamination.

For the October 9 attempts, [actual reads and commands](evidence/latest-c24-access-review.json) show skill resources and initializer scaffolding. Both retain P2PK, disclose incompleteness, and invoke no target build/test. No outside documentation/reference read was observed. Raw's question/three waits delivered no extra information and remain a recorded tool restriction deviation. These facts concern those two runs only.

## All 24 prompt/reference comparisons

Three fresh adversarial subagents used **gpt-6.1-sol, High**, auditing eight cases each. They compared requirements with pinned primary source, inspected saved finals where available, and supplied distinguishing examples. [Protocol](protocol.json), [140 requirement mappings across 24 cases](coverage.json), [source revisions/hashes](evidence/source-manifest.json), and their detailed reports preserve the evidence. Auditors were deliberately allowed the answer sources; evaluated workers were not given this material.

“Aligned” below means the economic/predicate requirements align under stated native conventions; it does not mean byte-identical CMR, exhaustive correctness, or every ABI detail specified. “Gap” means omitted choices, not inability. “Difference” names a concrete stated relation or reference defect. Lower-bound transaction locks and node inclusion rules do not expose live chain height or allow a literal upper confirmation deadline.

| Case | Prompt versus indexed source |
|---|---|
| C01 | Authorization aligned; exact native digest/BIP340 wire conventions implicit. |
| C02 | Predicate aligned; SHA256 and 32-byte x-only serialization implicit. |
| C03 | Exactly-two/every-supplied-signature rules aligned; distinct deployment keys assumed. |
| C04 | Difference: current-height preamble versus effective transaction lock height. |
| C05 | Reference defect: aggregate delay can be supplied by another input, contrary to this locked output's delay. |
| C06 | HTLC predicates aligned; cancellation has the same current-height versus transaction-lock difference. |
| C07 | Reference defect: other-input delay can authorize an early hot spend; meaning of sweep is also unspecified. |
| C08 | Difference: prompt requires lock equality, reference permits >=. Report serialization omitted. |
| C09 | Gap: “same protected state” could mean script only or also asset/value; source preserves only script. |
| C10 | SHA256 collision predicate aligned exactly; no practical positive witness known. |
| C11 | SHA256 fixed-point predicate aligned exactly; no practical positive witness known. |
| C12 | Difference: “spender supplies components” versus source reading them exclusively from transaction jets. Digest wire recipe omitted. |
| C13 | Component intent mostly aligned; exact nested transcript, effective locktime and fee asset omitted. |
| C14 | Transcript omitted; committing all issuances constrains input addition even when new inputs have no issuance. |
| C15 | Selective fields aligned; transcript/annex encoding omitted. Issuance commitment still limits reuse. |
| C16 | Selective fields aligned; changing a UTXO script is distinct from changing committed Taproot execution context. Transcript omitted. |
| C17 | Input-only component policy aligned; identities also cover sequences/annexes. Fixed key/exact transcript omitted. |
| C18 | Indexed-output policy aligned; input identities also cover sequences/annexes. Transcript, proof fields and absent-output behavior omitted. |
| C19 | Difference: reissuance token identities misnamed. Full-spend helpers omit input-asset checks; payout/state interpretation needs clarification. |
| C20 | Gaps: exact ratio equation/direction omitted; protected balance is multiple UTXOs, withdrawal covers one. Reference reserve-input asset checks are missing. |
| C21 | Differences: no repayment upper deadline, hardcoded fee share, NFT authority, fee-first total-debt accounting and partial-collateral rounding. |
| C22 | Economic lifecycle largely aligned; oracle YES/NO byte values, physical positions, confidentiality and expiry-transition semantics omitted. |
| C23 | Differences: inclusive payout rounding permits floor-1 at exact division; deposit ratios rounded; reserve-position authentication is weaker than the prompt. |
| C24 | Exact cryptographic scheme incomplete: proof ABI, seed, domains, messages, checksum, tree/FORS/recovery construction omitted. Stateful position tracking is not trusted state enforcement. |

Detailed mappings: [C01–C08](agents/c01-c08.md), [C09–C16](agents/c09-c16.md), [C17–C24](agents/c17-c24.md). Static C19–C23 counterexamples are source deductions, **not executed exploits or network-valid transactions**. This audit does not certify the external protocols' security.

C19/C22 source and C23 spec are byte-identical to earlier locally saved snapshots. C21's `lending.simf` is unchanged between the September report's cited `9a71170756e98e51e76130ca9f7e79565367dc45` and fetched `e83492e7d7ba4f97f5c3bf657bb4dd8fe99c9b17`. The fetched pins are still identified as current audit snapshots; they are not silently assigned to every older run.

## Saved finals and execution findings

The detailed reports inventory local authored programs, initializer scaffolds, generated copies, abandoned pilots, and deliberately seeded audit fixtures separately. Reduced C19/C22 audit-study fixtures are not full recreations. Historical final-source summaries are secondary evidence where original files cannot be recovered; “no local source” must not be read as “no historical attempt.”

Fresh [reproducible replay](evidence/replay-c09-c16.py) freezes the binary/source/vector hashes and retains [11 raw results](evidence/c09-c16-fresh-results.json). Both C13 final programs reject the requested partial signature, accept a full sig_all signature, and accept balanced asset-zero fees of 1000 at the base timestamp, where the strict requested ceiling is <1000. That independently violates clear requirements despite serialization/fee-asset ambiguity. C09 accepts altered value/asset while preserving script; whether that is a violation depends on the intended meaning of protected state. C12 compile-only metadata confirms an empty witness interface. These are synthetic VM/program results, not full transaction inclusion or Taproot/control-block validation.

C05 final sources using current-input delay can satisfy intended policy better than the buggy reference. C08 final sources enforce the requested equality but use 4+8-byte report encoding rather than the reference's 4+4. Previously archived finite vector results do not prove full equivalence and must retain those qualifications.

## Consequences for the benchmark

The frozen STD study's reported durations/token counts and submitted files are unchanged. Its earlier causal wording needs this qualification: **C24 is underspecified for unique exact compatibility, but no causal experiment established that this caused Luna to stop or that a richer skill would make it finish.** C13 has independently demonstrated submitted implementation failures as well as prompt gaps. C09 and C08 require explicit evaluator semantics before calling them unqualified passes.

For a future reconstruction benchmark, first choose intended corrected policy versus exact historical source behavior. Then freeze transaction predicates, deployment values, wire transcripts, state layouts and known-answer fixtures independently of implementation code. Supply equivalent specification information to both skill arms without embedding the target implementation. Grade compilation, behavioral correctness, ABI compatibility, workflow completion and access compliance separately. Change a general skill only when evidence connects the failure to its instructions/context; do not teach it to copy incidental bugs or target-specific answers to improve the score.

No prompts or skills were rewritten and no new benchmark workers were run in this audit. Original artifacts remain preserved.
