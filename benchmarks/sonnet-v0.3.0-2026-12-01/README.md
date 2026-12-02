# simplicityhl-simplex: smaller, modular, STD and fuzzing — Sonnet 5.5, 1–2 December 2026

The question: can the skill get smaller while it learns three things a reviewer asked for, without getting worse at finishing tasks? The three things: split contracts into modules, use the standard library (STD), and write fuzz tests.

v3 is the skill before this work. v8 is the result of the planned comparison. v9 is v8 without the rule that every helper gets its own test; it is now in `skills/simplicityhl-simplex` (see [v9](#v9-no-direct-helper-tests)). v4 to v7 are the development steps, run only on dev tasks. Every session is a fresh `claude -p` session of `claude-sonnet-5-5` with two tools (its own workspace's files and the `simplex` CLI). It has no settings, memory, skills or network. `simplex install` reaches only a local mirror of `simplicityhl-std`. Isolation is as in [the Haiku benchmark](../haiku-v0.3.0-2026-11-30/README.md). 68 sessions, $28.76 at list price, plus 16 v9 sessions, $7.63.

## Results

Two runs per task and version. Dev tasks were used to change the skill; holdout tasks were not, and v8 was frozen before it ran on them.

| | v3 | v8 |
|---|---|---|
| Contracts correct, dev (C05 C09 C20 C23) | 8/8 | 8/8 |
| Contracts correct, holdout (C13 C18 C19) | 6/6 | 6/6 |
| Fuzz mutation score, dev (F1 F2) | 0.00 | 0.92 |
| Fuzz mutation score, holdout (F3 F4) | 0.00 | 0.97 |
| Logic outside the entry file | 0.00 | 0.59 |
| Duplicated function lines | 0.06 | 0.00 |
| Helpers tested directly by name | – (no helpers) | 0.90 |
| STD functions imported per contract | 0.0 | 5.8 |
| STD functions re-implemented per contract | 3.1 | 0.5 |
| Words an agent reads in a typical contract task | 4,958 | 2,602 |

**Speed and cost, paired by task (geometric mean of v8/v3):**

| | Contracts only (8 tasks) | All tasks (12) |
|---|---|---|
| Cost | 0.99 | 1.08 |
| Seconds | 1.17 | 1.34 |
| Turns | 1.35 | 1.34 |
| Input tokens | 1.10 | 1.22 |

## What can be concluded

- **Finishing did not get worse.** Every graded contract is correct in both versions. C21 has no grader; in all four runs the agent reports the full predicate built and its own tests passing (12–27 tests).
- **Fuzzing is new.** With v3, Sonnet never wrote a test the fuzz engine ran. With v8 it caught 8 or 9 of 9 planted bugs on every task, including the two holdout tasks.
- **Structure follows the request.** v8 contracts keep `main` in the entry file and the logic in modules. No function is duplicated. STD is used. Eight re-implementations remain over 16 runs, all one-line wrappers: checked `mul_64` and `sub_64` (three), a conversion (two), `not`, an OP_RETURN assertion and an asset assertion.
- **It is slower, not cheaper.** The skill is half the size, but the agent now installs STD, writes more files and tests its helpers. Contracts take about 17% longer and 35% more turns, at the same cost. Fuzz tasks cost more because v8 writes real fuzz tests and v3 wrote none. The helper tests never caught a bug: in no v8 run did a failing `tests/helpers.rs` test lead to a change in `simf/lib/`. v9 removes that rule.
- Two runs per task are evidence about these runs, not a precise estimate.

## v9: no direct helper tests

v8 asked for one direct test of every `pub fn` in `simf/lib/`, in `tests/helpers.rs`. Helpers are made of formally verified jets and STD functions, and the contract tests already run them through every path, so v9 drops that sentence from step 5. Everything else is v8. Only the 8 contract tasks were run, 2 runs each, after all v8 results were known.

| Contract tasks | v3 | v8 | v9 |
|---|---|---|---|
| Correct (C21 has no grader) | 14/14 | 14/14 | 14/14 |
| Turns per session | 32.7 | 45.8 | 39.1 |
| Seconds per session | 122 | 150 | 149 |
| Cost per session, USD | 0.47 | 0.50 | 0.48 |
| Logic outside the entry file | 0.00 | 0.59 | 0.66 |
| STD functions imported | 0.0 | 5.8 | 6.5 |
| STD functions re-implemented | 3.1 | 0.5 | 0.3 |
| Helpers tested directly by name | – | 0.90 | 0.28 |

Paired by task (geometric mean), v9/v8: turns 0.87, seconds 1.03, cost 1.00. v9/v3: turns 1.17, seconds 1.21, cost 0.99. The rule cost about 7 turns per contract but almost no time or money: the extra turns were short test edits. Both C21 runs end with all tests passing (13 and 21). Fuzz tasks were not rerun; the removed sentence is about contract tests.

## Metrics

All are scripts; no model judges anything.

**Correctness**: `grade.py` of the Haiku benchmark, unchanged except for C19's parameter binding (see amendments). It runs the submitted source on real transaction environments and counts a rejection only at execution.

**Fuzz mutation score** (`grade_fuzz.py`, tasks in `fuzz_tasks.py`). The agent gets a correct contract and its specification, and writes fuzz tests. The tests must pass on the contract. Then each of 9 planted bugs replaces one line, and a bug counts as caught only if the fuzz engine reports it (unsound, liveness, lock or authorization bypass). A test that fails for another reason, or hand-written cases wrapped in `#[simplex::fuzz]`, do not count. The fuzz seed is fixed. `controls.py` checks calibration: reference tests catch 9/9 on every task, and five fake suites score 0.

**Structure** (`metrics.py`, `--self-test` runs 15 controls):

- **separated**: share of function lines in files without `main`.
- **duplicated**: share of function lines whose function appears in two files.
- **helpers tested**: share of `pub fn` in modules that tests mention by name.
- **STD used**: functions imported from `std`.
- **reinvented**: local functions that behave exactly like an STD function of the same type. The probe executes both on edge values, equal pairs and seeded random values, and compares acceptance and results. It recognizes 188 of 250 STD functions copied under other names, and flags none of four near-misses.

## Limits

- I wrote the fuzz tasks, their bugs, the references and `fuzz.md`. Two tips in `fuzz.md` (check the first and last byte of a hash; put the program at the wrong index) match planted bugs, so fuzz scores favor v8.
- v8 tells agents to install STD and test helpers, and the structure metrics measure exactly that. They show the skill is followed, not that the code is better.
- The STD mirror is `simplicityhl-std` at v0.2.0 (`b04a022`).
- One v3 session was cut off by the usage limit. It is in `runs-excluded/` and was repeated.
- Grader corrections, all applied to every version and followed by revalidation, are listed in `protocol.json`.

## Reproduce

Provision as for the Haiku benchmark (Simplex 0.3.0 with offline `init`, stripped cargo home, warm target), plus a bare mirror of `simplicityhl-std` in `BENCH/mirror`. Build `probe/` with `cargo build --release`. Then:

```bash
python3 metrics.py --self-test PATH/TO/simplicityhl-std
python3 controls.py BENCH
python3 run.py v8 inputs/v8 --bench BENCH --cases F1 F2 F3 F4 C05 C09 C20 C23 C13 C18 C19 C21 --reps 2
python3 run.py v9 inputs/v9 --bench BENCH --cases C05 C09 C20 C23 C13 C18 C19 C21 --reps 2
python3 grade_all.py BENCH PATH/TO/simplicityhl-std v8
python3 grade_all.py BENCH PATH/TO/simplicityhl-std v9
python3 report.py v3 v8 v9
python3 check_samples.py inputs/v8 WORKDIR
```

`run.py` skips finished runs and stops starting new ones at 85% of a usage window; `full.sh` and `resume.sh` interleave versions and wait for a reset. `results.csv` has every run.
