#!/usr/bin/env python3
"""Grade runs/ARM/*: correctness, fuzz mutation score, structure. grade_all.py BENCH STD ARM..."""
import json, sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
HERE = Path(__file__).resolve().parent
OLD = HERE.parent / 'haiku-v0.3.0-2026-11-30'
bench, std = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
def one(d):
    d = Path(d); case = d.name.split('-')[0].upper(); p = d / 'project'; out = {}
    try:
        if case.startswith('F'):
            sys.path.insert(0, str(HERE)); import grade_fuzz; out['fuzz'] = grade_fuzz.score(case, p, bench)
        else:
            sys.path.insert(0, str(OLD)); import grade, metrics
            if case in grade.CASES or case == 'C23': g = grade.grade_run(p, case); out['correct'] = g['ok']; out['checks'] = f"{g['passed']}/{g['total']}"; out['failed'] = g['failed'][:6]; out['error'] = g.get('error')
            out['structure'] = metrics.measure(p, std)
    except Exception as e: out['error'] = repr(e)
    (d / 'grade.json').write_text(json.dumps(out, indent=1) + '\n'); return d.name, out
if __name__ == '__main__':
    sys.path.insert(0, str(HERE))
    for arm in sys.argv[3:]:
        ds = [str(d) for d in sorted((HERE / 'runs' / arm).iterdir()) if (d / 'metrics.json').exists() and (d / 'project').exists()]
        with ProcessPoolExecutor(6) as ex:
            for n, o in ex.map(one, ds):
                f = o.get('fuzz'); s = o.get('structure'); print(arm, n, f"fuzz {f['score']} ({f.get('killed')}/{f['bugs']}, {f['fuzz_tests']} tests, {f['correct']})" if f else f"correct {o.get('correct')} {o.get('checks')}", '' if not s else f"separated {s['separated']} dup {s['duplicated']} std {len(s['std_used'])} reinvented {len(s['reinvented'])}", o.get('error') or '', flush=True)
