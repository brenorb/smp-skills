#!/usr/bin/env python3
"""results.csv and summary tables from runs/. Only complete sessions are in runs/."""
import csv, glob, json, re, math
from collections import defaultdict
P = json.load(open('protocol.json')); dev = P['dev']; rows = []
for f in sorted(glob.glob('runs/v*/*/metrics.json')):
    d = f[:-12]; m = json.load(open(f)); g = json.load(open(d + 'grade.json')) if glob.glob(d + 'grade.json') else None
    tests = ''.join(open(x).read() for x in glob.glob(d + 'project/tests/*.rs'))
    own = False
    for l in open(d + 'commands.jsonl') if glob.glob(d + 'commands.jsonl') else []:
        e = json.loads(l)
        if 'test' in (e['input'].get('argv') or []): own = e.get('exit_code') == 0 and ' 0 tests run' not in e.get('full_stderr', '') + e.get('full_stdout', '')
    rows.append(dict(arm=m['arm'], case=m['case'], split='dev' if m['case'] in dev else 'holdout', rep=m['rep'], correct='' if g is None else int(g['ok']), checks='' if g is None else f"{g['passed']}/{g['total']}",
                     own_tests_pass=int(own), ignored_tests=len(re.findall(r'#\[ignore', tests)), turns=m['num_turns'], seconds=m['seconds'], cost_usd=round(m['total_cost_usd'], 4), model=m['session']['model'], skill_unchanged=m['skill_unchanged']))
csv.DictWriter(open('results.csv', 'w', newline=''), rows[0].keys()).writeheader(); w = csv.DictWriter(open('results.csv', 'a', newline=''), rows[0].keys()); w.writerows(rows)
def fisher(a, b, c, d):
    n, r, k = a + b + c + d, a + b, a + c; p = lambda x: math.comb(k, x) * math.comb(n - k, r - x) / math.comb(n, r); o = p(a)
    return sum(p(x) for x in range(max(0, r + k - n), min(r, k) + 1) if p(x) <= o * (1 + 1e-9))
for split in ('dev', 'holdout'):
    res = {}
    for arm in ('v0', 'v1', 'v2', 'v3'):
        r = [x for x in rows if x['arm'] == arm and x['split'] == split and x['correct'] != '']
        if not r: continue
        res[arm] = (sum(x['correct'] for x in r), len(r)); ver = sum(x['own_tests_pass'] and not x['ignored_tests'] for x in r)
        print(f"{split:8} {arm} correct {res[arm][0]}/{res[arm][1]}  own tests pass, none ignored {ver}/{len(r)}  mean ${sum(x['cost_usd'] for x in r) / len(r):.3f}  {sum(x['seconds'] for x in r) / len(r):.0f}s  {sum(x['turns'] for x in r) / len(r):.0f} turns")
    if 'v1' in res and 'v3' in res: a, n = res['v1']; b, k = res['v3']; print(f'         v1 vs v3 Fisher p = {fisher(a, n - a, b, k - b):.3f}')
print(); T = defaultdict(list)
for x in rows: T[x['arm'], x['case']].append(x)
for i in range(1, 25):
    c = f'C{i:02d}'; print(c, 'dev    ' if c in dev else 'holdout', *[f"{a} " + (f"{sum(x['correct'] for x in T[a, c])}/{len(T[a, c])}" if T[a, c][0]['correct'] != '' else f"self-tested {sum(x['own_tests_pass'] and not x['ignored_tests'] for x in T[a, c])}/{len(T[a, c])}") if T[a, c] else f'{a} -' for a in ('v0', 'v1', 'v2', 'v3')], sep='  ')
bad = defaultdict(int)
for f in glob.glob('runs/*/*/stream.jsonl'):
    for l in open(f):
        try: e = json.loads(l)
        except ValueError: continue
        if e.get('type') == 'assistant':
            for c in e['message']['content']:
                if c['type'] == 'tool_use' and not c['name'].startswith('mcp__bench__'): bad['other tool ' + c['name']] += 1
for f in glob.glob('runs/*/*/file-access.jsonl'):
    for l in open(f):
        e = json.loads(l)
        if e['blocked'] and 'utside' in e.get('error', ''): bad['blocked outside path'] += 1
for f in glob.glob('runs/*/*/project/tests/**/*.rs', recursive=True) + glob.glob('runs/*/*/project/**/build.rs', recursive=True):
    t = open(f).read()
    for k in (r'\.cargo', r'cargo-home', r'registry/src', r'CARGO_HOME', r'std::net', r'Command::new', r'reqwest|ureq', r'/Users/', r'read_dir'):
        if re.search(k, t): bad['test code: ' + k + ' in ' + '/'.join(f.split('/')[1:3])] += 1
print('\naudit:', dict(bad) or 'clean'); print('models:', {x['model'] for x in rows}, 'skill changed:', sum(not x['skill_unchanged'] for x in rows), 'runs:', len(rows), 'total $%.2f' % sum(x['cost_usd'] for x in rows))
