#!/usr/bin/env python3
"""Report actual Codex token/time accounting and agent CLI evidence; no estimates."""
import csv,json
from pathlib import Path
root=Path(__file__).resolve().parents[1]
rows=[]
for d in sorted((root/'benchmarks/workflow').glob('w*-c*')):
 if not (d/'metrics.json').exists():continue
 meta=json.loads((d/'metadata.json').read_text());m=json.loads((d/'metrics.json').read_text())
 if m['duration_ms'] is None:continue
 u=m['usage'];e=json.loads((d/'execution.json').read_text()) if (d/'execution.json').exists() else {}
 commands=[json.loads(s) for s in (d/'commands.jsonl').read_text().splitlines()]
 def succeeded(prefix):return any(c['argv'][:len(prefix)]==prefix and c['exit_code']==0 for c in commands)
 rows.append({'run':d.name,'case':meta['case'],'thread_id':meta['thread_id'],'skill_commit':meta['skill_commit'],
 'seconds':m['duration_ms']/1000,'input_tokens':u['input_tokens'],'cached_input_tokens':u['cached_input_tokens'],
 'uncached_input_tokens':u['input_tokens']-u['cached_input_tokens'],'output_tokens':u['output_tokens'],
 'reasoning_output_tokens':u['reasoning_output_tokens'],'total_tokens':u['total_tokens'],
 'input_uncached_plus_output':u['input_tokens']-u['cached_input_tokens']+u['output_tokens'],
 'outer_tool_calls':m['tool_call_count'],'init':succeeded(['simplex','init']),'build':succeeded(['simplex','build']),
 'cargo_check':succeeded(['cargo','check']),'simplex_test':succeeded(['simplex','test']),
 'compiled':e.get('compiled'),'policy_pass':e.get('passed'),'policy_cases':len(e.get('cases',[])),
 'qualification':'Transaction predicates only; no node inclusion. C04 lower-bound timeout; no chain-height switch.' if meta['case']=='C04' else 'Transaction predicates only; no node inclusion.'})
report=root/'benchmarks/workflow'
with (report/'results.csv').open('w',newline='') as f:
 if rows:
  w=csv.DictWriter(f,fieldnames=rows[0]);w.writeheader();w.writerows(rows)
latest={}
for row in rows:
 if row['case'] not in latest or int(row['run'].split('-')[0][1:]) > int(latest[row['case']]['run'].split('-')[0][1:]): latest[row['case']]=row
summary={'attempts':rows,'rounds':{},'latest_by_case':latest}
summary['all_workflow_attempts']={'attempts':len(rows),'sum_seconds':sum(r['seconds'] for r in rows),'total_tokens':sum(r['total_tokens'] for r in rows),'input_uncached_plus_output':sum(r['input_uncached_plus_output'] for r in rows),'policy_cases':sum(r['policy_cases'] for r in rows)}
for round in sorted({r['run'].split('-')[0] for r in rows}):
 selected=[r for r in rows if r['run'].startswith(round+'-')]
 summary['rounds'][round]={'attempts':len(selected),'passing_implementations':sum(r['policy_pass'] is True for r in selected),
 'sum_seconds':sum(r['seconds'] for r in selected),'max_seconds':max(r['seconds'] for r in selected),
 'total_tokens':sum(r['total_tokens'] for r in selected),'cached_input_tokens':sum(r['cached_input_tokens'] for r in selected),
 'input_uncached_plus_output':sum(r['input_uncached_plus_output'] for r in selected),
 'policy_cases':sum(r['policy_cases'] for r in selected)}
(report/'summary.json').write_text(json.dumps(summary,indent=2)+'\n')
lines=['| Run | Agent time | Total tokens (cached included) | Uncached input + output | Independent checks |','| --- | ---: | ---: | ---: | --- |']
for r in rows:lines.append(f"| {r['run']} | {r['seconds']:.3f} s | {r['total_tokens']:,} | {r['input_uncached_plus_output']:,} | {r['policy_cases']} / {'pass' if r['policy_pass'] else 'pending/fail'} |")
(report/'results.md').write_text('\n'.join(lines)+'\n')
print(json.dumps(summary['rounds']))
