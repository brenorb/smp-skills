# Prompt corrections against pinned references

The corrected requests describe the actual pinned acceptance predicates, including their omissions and unusual behavior. They do not repair upstream contracts or substitute intended safer policies. The parent-directory request set remains anonymous; its companion index identifies immutable source revisions and the selected implementation variants.

`original/` preserves the two inputs before correction. `corrected/` stores the exact final parent-file bytes. `drafts/` records authored sections. `reviews/` records independent adversarial review and follow-up findings. The source revisions are those in the preceding [specification audit](../spec-audit-2026-10-09/evidence/source-manifest.json).

Only auditors and specification authors receive pinned implementation sources. Future evaluated workers should receive the shared conventions, their selected corrected request, and the selected local skill. They must not receive this index, audit reports, reference fixtures, or source repositories. Historical submissions, worker prompts, timings and token measurements are frozen and are not rescored as if they had received the corrected requests.

## Changes

- Defined native BIP340 signatures, transaction-derived fields, byte encodings and effective transaction locks instead of live chain height.
- Made C05/C07's aggregate-input delay and C09's script-only continuation explicit. Corrected C08's lower-bound comparison and oracle message widths.
- Specified exact C12–C18 hash transcripts, C13's strict asset-zero fee ceiling, and conditional signature reuse.
- Specified C19–C22 branch layouts, asset/commitment handling, authority, state hashes, rounding and intentionally absent checks. Distinguished host construction from each input predicate.
- Selected C23's seven split predicates and specified their wrapping/checked arithmetic and inclusive rounding bounds.
- Replaced C24's scheme outline with its complete typed proof and addressed-hash algorithm, including the nonstandard forest/path rules and unused data.
- Replaced moving source links with six immutable repository revisions. The companion index selects C24's actual verifier and reachable modules.

## Verification

Fresh **gpt-6.1-sol, High** reviewers independently inspected C01–C18, C19–C24, and then the complete 24-case candidate. The first pass found an unassigned C01 example key, which was fixed to A and rechecked. Draft point-notation and zero-denominator ambiguities were also resolved from native implementations before the final candidate was assembled. The complete-set pass found no remaining major or minor mismatch; this is source-review evidence, not a formal proof of equivalence or a completed worker benchmark.

Reports: [C01–C18 first pass](reviews/c01-c18-round1.md), [C19–C24 first pass](reviews/c19-c24-round1.md), and [all 24 second pass](reviews/all24-round2.md). The [input manifest](evidence/input-manifest.json) binds the original and corrected bytes; the [source manifest](evidence/source-manifest.json) binds 60 source files to their exact Git objects. The [native semantics manifest](evidence/native-semantics-manifest.json) records the inspected arithmetic/transaction-jet source hashes.

After provisioning the same local source caches, run `python3 benchmarks/spec-corrections-2026-10-09/evidence/validate-corrections.py --check-parent` from the repository root. This verifies all IDs, source/index pins and hashes, and exact equality of the revised parent files to `corrected/`. No skill files or upstream implementations were edited as part of this correction.

The [C24 fixture reconstruction](evidence/c24-reference-vectors.py) independently computes addressed SHA-256 messages with Python `hashlib`. [Recorded results](evidence/c24-reference-vectors.json) include both accepted reference proofs and mutation checks. These are compatibility checks of the mathematical reconstruction, not execution of a new SimplicityHL recreation or proof of equivalence over all inputs. No bundled upstream executable is run.
