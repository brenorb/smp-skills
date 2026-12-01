# simplicityhl-simplex on Simplex 0.3.0 — Haiku 5.5, 30 November 2026

Every run is a fresh `claude -p` session of `claude-haiku-5-5` with two tools (files in its own workspace, the simplex CLI), no settings, memory, skills or network, and a dependency cache with upstream contracts, tests and docs removed. 195 complete sessions, $14.58 at list price. `protocol.json` has the design, the dev/holdout split declared before any graded run, and every amendment.

## Results

Correct means every independent check passes on the unchanged submitted source. C21 and C22 have no independent grader.

| | v0 original (0.0.12) | v1 version update | v3 final |
|---|---|---|---|
| Dev (12 prompts, used for tuning) | 7/14 | 27/36 | 33/36 |
| Holdout (10 graded of 12, never used for tuning) | 15/16 | 30/30 | 30/30 |
| Own tests pass, none ignored, dev | 3/14 | 28/36 | 36/36 |
| Own tests pass, none ignored, holdout | 8/16 | 28/30 | 30/30 |
| P2PK on regtest from the skill alone | – | – | 3/3 |

v2 was an intermediate version, run on dev only (17/19). v0 replicates are incomplete because of a usage limit; it is a reference, not a matched arm.

## What can be concluded

- **The v1 to v3 gain in correctness is C23 and C24: 0/6 to 6/6.** All six v1 sessions reported that 128-bit comparison, integer splitting or iteration did not exist. These are dev prompts and the skill was changed because of them, so this shows the gap was filled, not how the skill does on unseen tasks of that kind. Over all dev runs, Fisher p = 0.11.
- **The holdout shows no regression and cannot show a gain in correctness**: v1 was already at 30/30.
- **Not cheaper.** Holdout v3/v1 per prompt, geometric mean: cost 0.98 (lower on 4 of 12), time 0.85 (8 of 12), turns 0.87 (9 of 12).
- **C11 is unsolved, 0/9 across v0 to v3 complete runs.** Haiku reads "equals the value" as a missing target and adds a parameter, even with an explicit rule against it. The prompt could say "equals that same 32-byte value".
- **C21 and C22 did not improve**: own tests pass in 2/3 and 1/3 for both v1 and v3. At least one of those passing suites (C22) covers no acceptance, so this column is weak evidence.
- The "own tests" rows are the agent's suite, not a judgment of its quality.

## Grader

`grade.py` searches the witness layout on a positive case, then runs all checks on real transaction environments; a rejection counts only at execution. It accepts all 20 available reference contracts (C01–C20) and rejects all 41 mutants of C01–C18 (`mutants.py`). C19 and C20 were not mutation tested. C23 is compared with a Python model on 4,139 transactions, 1,256 accepting. C24 runs both published proofs, seven freshly signed ones and their mutations, with expectations from the earlier independent hashlib model. Three grader mistakes were found and fixed during the work, each followed by revalidation and a regrade of all arms; see the amendments.

## Limits

- The CLI is 0.3.0 built from `64f5fe7` (the v0.3.0 tag) with `init` pinned instead of querying crates.io. Elements, Electrs and nextest come from the installed 0.2.0 release.
- The C16 prompt lacked a definition from C15 in the first batch; those runs are excluded and were repeated with it.
- 86 sessions cut off by the usage limit are in `runs-excluded/` and were never graded as results.
- Isolation: the network and file denials of the session profile were verified with curl and cat. Three file requests outside a workspace were attempted and refused, two of them looking for dependency sources under v0.
- The edit of v3 that targeted C11 did nothing; it was kept because v3 was the version that had been measured.

`results.csv` has every run. Reproduce: `run.py`, `grade.py`, `report.py`, `check_samples.py`; frozen skills are in `inputs/`.
