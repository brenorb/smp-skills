#!/usr/bin/env python3
"""Mutation score of fuzz tests.

  grade_fuzz.py TASK PROJECT BENCH   score one project
The project's tests run unchanged against the correct contract (must pass) and against every planted bug
(must fail, as a test failure and not as a build error). Only `#[simplex::fuzz]` tests run. score = killed / bugs,
and 0 if the tests fail on the correct contract or no fuzz test ran. A kill counts only if the fuzz engine itself
reported it: hand-written cases wrapped in `#[simplex::fuzz]` are not fuzzing.
"""
import json, os, re, shutil, subprocess, sys, tempfile
from pathlib import Path
from fuzz_tasks import TASKS
HERE = Path(__file__).resolve().parent

def env(bench, target):
    return dict(os.environ, PATH=f'{bench}/toolbox/bin:/opt/homebrew/bin:/usr/bin:/bin', CARGO_HOME=f'{bench}/cargo-home', CARGO_NET_OFFLINE='true', CARGO_TARGET_DIR=str(target), RUST_BACKTRACE='0')
def run(args, cwd, e):
    try: r = subprocess.run(['simplex', *args], cwd=cwd, env=e, text=True, capture_output=True, timeout=240)
    except subprocess.TimeoutExpired: return 124, 'timeout'
    return r.returncode, re.sub(r'\x1b\[[0-9;]*m', '', r.stdout + r.stderr)
def score(task, project, bench):
    t = TASKS[task]; out = dict(task=task, bugs=len(t['bugs']))
    with tempfile.TemporaryDirectory(dir=bench) as d:
        d = Path(d); p = d / project.name; target = d / 'target'
        shutil.copytree(project, p, ignore=shutil.ignore_patterns('target', '.git', 'artifacts', 'fuzz-failures'))
        toml = p / 'Simplex.toml'
        if not re.search(r'^\s*\[test\.fuzz\]', toml.read_text(), re.M):
            toml.write_text(toml.read_text() + '\n[test.fuzz]\nseed = 20261201\n')   # reproducible scores
        subprocess.run(['cp', '-cR', bench / 'warm-target', target], check=True); e = env(bench, target)
        def attempt(source):
            (p / 'simf/contract.simf').write_text(source); shutil.rmtree(p / 'fuzz-failures', ignore_errors=True)
            c, o = run(['build'], p, e)
            if c: return 'build', o
            c, o = run(['test', '--fuzz', '--no-fail-fast'], p, e)
            m = re.search(r'Summary \[[^\]]*\]\s+(\d+) tests? run: (\d+) passed(?:[^,]*)(?:, (\d+) failed)?', o)
            if c == 124: return 'timeout', o
            if not m: return 'error', o
            return ('pass' if c == 0 and int(m[1]) else 'none' if not int(m[1]) else 'fail'), o
        state, log = attempt(t['src']); out['correct'] = state; out['fuzz_tests'] = int((re.search(r'(\d+) tests? run', log) or [0, 0])[1])
        if state != 'pass':
            out.update(score=0.0, killed=0, log=log[-1500:]); return out
        res = []
        for a, b in t['bugs']:
            assert t['src'].count(a) >= 1, a
            s, l = attempt(t['src'].replace(a, b, 1)); kind = re.search(r'\b(unsound: |liveness: |lock bypass|authorization bypass|never accepted|no (?:case|spend)[^\n]{0,60}accept|accepted no|broken setup)', l) if s == 'fail' else None
            res.append(dict(bug=f'{a.strip()[:60]} -> {b.strip()[:60] or "(removed)"}', result=s, finding=kind[0] if kind else None))
        out['results'] = res; out['killed_by_any_test'] = sum(r['result'] == 'fail' for r in res)
        out['killed'] = sum(r['result'] == 'fail' and r['finding'] is not None for r in res)   # only findings of the fuzz engine count
        out['invalid'] = sum(r['result'] in ('build', 'error') for r in res); out['score'] = round(out['killed'] / len(res), 3)
    return out
if __name__ == '__main__': print(json.dumps(score(sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3]).resolve()), indent=1))
