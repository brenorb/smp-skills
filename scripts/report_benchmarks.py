#!/usr/bin/env python3
"""Build machine-readable benchmark tables from preserved, completed runs."""
import csv
import json
from pathlib import Path

root=Path(__file__).resolve().parents[1]
rows=[]
for run in sorted((root/'benchmarks/runs').iterdir()):
    meta=json.loads((run/'metadata.json').read_text())
    metrics=json.loads((run/'metrics.json').read_text())
    execution=json.loads((run/'execution.json').read_text())
    usage=metrics['usage']
    status='qualified-pass' if meta['case']=='C04' and execution.get('passed') else ('pass' if execution.get('passed') else 'compile-fail')
    rows.append({'run':run.name,'case':meta['case'],'skill_commit':meta['skill_commit'],
        'model':metrics['model'],'reasoning_effort':metrics['reasoning_effort'],'thread_id':metrics['thread_id'],
        'input_tokens':usage['input_tokens'],'cached_input_tokens':usage['cached_input_tokens'],
        'output_tokens':usage['output_tokens'],'reasoning_output_tokens':usage['reasoning_output_tokens'],
        'total_tokens':usage['total_tokens'],'seconds':metrics['duration_ms']/1000,
        'tool_calls':len(metrics['tool_calls']),'compile_passed':execution['compiled'],
        'execution_cases':len(execution.get('cases',[])),'execution_passed':execution.get('passed',False),'status':status})
with (root/'benchmarks/results.csv').open('w') as file:
    writer=csv.DictWriter(file,fieldnames=list(rows[0]));writer.writeheader();writer.writerows(rows)
summary={'runs':rows,'totals':{'tokens':sum(r['total_tokens'] for r in rows),
    'summed_agent_seconds':round(sum(r['seconds'] for r in rows),3),
    'tool_calls':sum(r['tool_calls'] for r in rows)}}
for prefix in ['r1','r2']:
    group=[r for r in rows if r['run'].startswith(prefix)]
    summary[prefix]={'compile_passes':sum(r['compile_passed'] for r in group),
        'execution_cases':sum(r['execution_cases'] for r in group),
        'execution_passes':sum(r['execution_passed'] for r in group),'tokens':sum(r['total_tokens'] for r in group),
        'summed_agent_seconds':round(sum(r['seconds'] for r in group),3)}
(root/'benchmarks/summary.json').write_text(json.dumps(summary,indent=2)+'\n')
print(json.dumps({k:v for k,v in summary.items() if k!='runs'},indent=2))
