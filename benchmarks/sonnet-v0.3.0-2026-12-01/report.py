#!/usr/bin/env python3
"""results.csv and the summary tables, from runs/ARM/*/{metrics,grade}.json. report.py [ARM ...]"""
import csv, glob, json, math, statistics, sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
P = json.loads((HERE / 'protocol.json').read_text())
SPLIT = {c: s.split()[1] for s, cs in P['tasks'].items() for c in cs}
ARMS = sys.argv[1:] or ['v3', 'v8']

rows = []
for f in sorted(glob.glob(str(HERE / 'runs/*/*/metrics.json'))):
    d = Path(f).parent
    m = json.loads(Path(f).read_text())
    g = json.loads((d / 'grade.json').read_text()) if (d / 'grade.json').exists() else {}
    fz, st = g.get('fuzz') or {}, g.get('structure') or {}
    u = m.get('usage') or {}
    rows.append(dict(
        arm=m['arm'], task=m['case'], split=SPLIT.get(m['case'], ''), rep=m['rep'],
        correct='' if 'correct' not in g else int(bool(g['correct'])),
        fuzz_score=fz.get('score', ''), fuzz_killed=fz.get('killed', ''), fuzz_tests=fz.get('fuzz_tests', ''),
        separated=st.get('separated', ''), duplicated=st.get('duplicated', ''), helpers_tested=st.get('helpers_tested', ''),
        std_used=len(st['std_used']) if st else '', reinvented=len(st['reinvented']) if st else '',
        cost_usd=round(m['total_cost_usd'], 4), seconds=m['seconds'], turns=m['num_turns'],
        output_tokens=u.get('output_tokens', 0),
        input_tokens=u.get('input_tokens', 0) + u.get('cache_read_input_tokens', 0) + u.get('cache_creation_input_tokens', 0),
        model=(m.get('session') or {}).get('model'), skill_unchanged=m['skill_unchanged']))
with open(HERE / 'results.csv', 'w', newline='') as out:
    w = csv.DictWriter(out, rows[0].keys())
    w.writeheader()
    w.writerows(rows)

def pick(arm, split=None, key=None, kind=None):
    r = [x for x in rows if x['arm'] == arm and (split is None or x['split'] == split)]
    if kind == 'C': r = [x for x in r if x['task'].startswith('C')]
    if kind == 'F': r = [x for x in r if x['task'].startswith('F')]
    return [x[key] for x in r if x[key] not in ('', None)] if key else r

def mean(xs): return f'{statistics.mean(xs):.2f}' if xs else '-'

print('| Metric | Split | ' + ' | '.join(ARMS) + ' |')
print('|---|---|' + '---|' * len(ARMS))
for split in ('dev', 'holdout'):
    cells = []
    for a in ARMS:
        c = pick(a, split, 'correct', 'C')
        cells.append(f'{sum(c)}/{len(c)}' if c else '-')
    print(f'| Contracts correct | {split} | ' + ' | '.join(cells) + ' |')
    for key, label in [('fuzz_score', 'Fuzz mutation score (mean)')]:
        print(f'| {label} | {split} | ' + ' | '.join(mean(pick(a, split, key, 'F')) for a in ARMS) + ' |')
for key, label in [('separated', 'Logic outside the entry file'), ('duplicated', 'Duplicated function lines'), ('helpers_tested', 'Helpers tested directly'),
                   ('std_used', 'STD functions imported'), ('reinvented', 'STD functions reinvented')]:
    print(f'| {label} | all | ' + ' | '.join(mean(pick(a, None, key, 'C')) for a in ARMS) + ' |')
for key, label in [('cost_usd', 'Cost per session, USD'), ('seconds', 'Seconds per session'), ('turns', 'Turns per session'), ('output_tokens', 'Output tokens'), ('input_tokens', 'Input tokens, incl. cache')]:
    print(f'| {label} | all | ' + ' | '.join(mean(pick(a, None, key)) for a in ARMS) + ' |')

# paired by task: ratio of means, so that one expensive task does not dominate
if len(ARMS) == 2:
    a, b = ARMS
    print()
    for key in ('cost_usd', 'seconds', 'turns', 'input_tokens'):
        ratios = []
        for t in sorted({x['task'] for x in rows}):
            x, y = pick(a, None, key), None
            xa = [r[key] for r in rows if r['arm'] == a and r['task'] == t]
            xb = [r[key] for r in rows if r['arm'] == b and r['task'] == t]
            if xa and xb: ratios.append(statistics.mean(xb) / statistics.mean(xa))
        if ratios:
            g = math.exp(statistics.mean(math.log(r) for r in ratios))
            print(f'{key}: {b}/{a} geometric mean over {len(ratios)} tasks {g:.2f}, lower on {sum(r < 1 for r in ratios)}')
    print()
    for t in sorted({x['task'] for x in rows}):
        line = []
        for arm in ARMS:
            r = [x for x in rows if x['arm'] == arm and x['task'] == t]
            if not r: line.append(f'{arm} -'); continue
            q = ('fuzz ' + ' '.join(str(x['fuzz_score']) for x in r)) if t.startswith('F') else ('correct ' + ' '.join(str(x['correct']) for x in r))
            line.append(f"{arm} {q}  ${statistics.mean(x['cost_usd'] for x in r):.2f} {statistics.mean(x['seconds'] for x in r):.0f}s")
        print(t, SPLIT.get(t, ''), ' | '.join(line))
print('\nsessions:', len(rows), 'models:', {x['model'] for x in rows}, 'skill modified by a session:', sum(not x['skill_unchanged'] for x in rows))
