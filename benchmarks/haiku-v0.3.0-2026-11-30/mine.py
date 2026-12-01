#!/usr/bin/env python3
"""Summarize where agents spent commands, for dev cases only (see protocol.json)."""
import json, sys, re, collections
from pathlib import Path
dev = json.load(open('protocol.json'))['dev']
for arm in sys.argv[1:]:
    for d in sorted(Path('runs', arm).iterdir()):
        if d.name[:3].upper() not in dev or not (d / 'metrics.json').exists(): continue
        m = json.load(open(d / 'metrics.json')); errs = collections.Counter(); ex = []
        n = 0
        for line in (d / 'commands.jsonl').open() if (d / 'commands.jsonl').exists() else []:
            e = json.loads(line); n += 1
            if e.get('exit_code', 1) == 0: continue
            t = e.get('full_stderr', '') + e.get('full_stdout', '') + str(e['result'].get('stderr', ''))
            t = re.sub(r'\x1b\[[0-9;]*m', '', t)
            for k in re.findall(r'(?:^|\n)\s*(error(?:\[E\d+\])?: [^\n]{0,110}|Error: [^\n]{0,130}|[^\n]*Grammar error[^\n]{0,90}|[^\n]*panicked at[^\n]{0,20}\n[^\n]{0,130}|Jet `[^\n]*|Cannot [^\n]{0,100})', t)[:3]:
                k = re.sub(r'/private\S*/', '', k.strip()); errs[k[:150]] += 1
        g = json.load(open(d / 'grade.json')) if (d / 'grade.json').exists() else {}
        print(f"## {arm} {d.name} ok={g.get('ok')} {m['seconds']}s turns={m.get('num_turns')} cmds={n} ${m.get('total_cost_usd', 0):.3f}")
        for k, c in errs.most_common(9): print('   ', c, k.replace('\n', ' | '))
