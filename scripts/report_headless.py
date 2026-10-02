#!/usr/bin/env python3
"""Summarize wire-token usage and unchanged-source grading; no LLM judge."""
import csv
import json
from pathlib import Path

root=Path(__file__).resolve().parents[1]
out=root/'benchmarks/headless'
retained=['q5-c01','q6-c02','q5-c03','q5-c04','q5-c05']
rows=[]
attempts=[]
for record in sorted(out.iterdir()):
    if not (record/'metadata.json').exists(): continue
    meta=json.loads((record/'metadata.json').read_text())
    if not (record/'metrics.json').exists():
        attempts.append({'run':record.name,'case':meta['case'],'started':False,'excluded':True})
        continue
    metrics=json.loads((record/'metrics.json').read_text())
    usage=[x['usage'] for x in metrics['api_requests'] if x.get('usage')]
    cached=[x.get('prompt_tokens_details',{}).get('cached_tokens') for x in usage]
    reasoning=[x.get('completion_tokens_details',{}).get('reasoning_tokens') for x in usage]
    metrics['usage']['cached_input_tokens']=sum(cached) if all(x is not None for x in cached) else None
    metrics['usage']['reasoning_tokens']=sum(reasoning) if all(x is not None for x in reasoning) else None
    metrics['usage']['uncached_input_plus_output']=metrics['usage']['total_tokens']-sum(cached) if all(x is not None for x in cached) else None
    metrics['external_timeout']=metrics['timed_out']
    metrics['time_limit_reached']=metrics['timed_out'] or 'Deadline exceeded' in (record/'stdout.jsonl').read_text()
    (record/'metrics.json').write_text(json.dumps(metrics,indent=2)+'\n')
    evidence=json.loads((record/'workflow-evidence.json').read_text()) if (record/'workflow-evidence.json').exists() else {}
    grade=json.loads((record/'execution.json').read_text()) if (record/'execution.json').exists() else {}
    audit=json.loads((record/'access-audit.json').read_text())
    workflow=all(evidence.get(k) for k in ['init','build','test','cargo_check','source_coverage','final_response_present'])
    row={'case':meta['case'],'run':record.name,'seconds':round(metrics['seconds'],3),
         **metrics['usage'],'api_requests':len(metrics['api_requests']),
         'missing_usage_requests':metrics['missing_usage_requests'],
         'api_roundtrip_seconds':round(sum(x.get('seconds',0) for x in metrics['api_requests']),3),
         'verified_low':metrics['verified_low'],'time_limit_reached':metrics['time_limit_reached'],
         'workflow_completed':workflow,'compiled':grade.get('compiled',False),
         'policy_passed':sum(x['passed'] for x in grade.get('cases',[])),
         'policy_cases':len(grade.get('cases',[])),
         'skill_unchanged':audit['skill_unchanged'],
         'passed':workflow and grade.get('passed',False) and metrics['verified_low'] and not metrics['time_limit_reached'],
         'excluded':record.name not in retained,'exclusion_reason':meta.get('exclusion_reason')}
    attempts.append(row)
    if record.name in retained: rows.append(row)
rows.sort(key=lambda x:x['case'])
totals={'seconds':round(sum(x['seconds'] for x in rows),3),
        'total_tokens':sum(x['total_tokens'] for x in rows),
        'uncached_input_plus_output':sum(x['uncached_input_plus_output'] or 0 for x in rows),
        'policy_passed':sum(x['policy_passed'] for x in rows),'policy_cases':sum(x['policy_cases'] for x in rows),
        'completed_workflows':sum(x['workflow_completed'] for x in rows),'passing_cases':sum(x['passed'] for x in rows)}
(out/'summary.json').write_text(json.dumps({'model':'incoai/Qwen3.8-27B-Splash','reasoning_effort':'low',
    'skill_changed':False,'retained':rows,'totals':totals,'all_attempts':attempts},indent=2)+'\n')
if rows:
    with (out/'results.csv').open('w') as f:
        writer=csv.DictWriter(f,fieldnames=list(rows[0]));writer.writeheader();writer.writerows(rows)
print(json.dumps(totals))
